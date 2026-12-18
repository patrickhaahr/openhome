use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use super::{Failure, Library, Remote, graphql};

#[cfg(test)]
mod tests;

const PAGE: &str = r"
    query ReadingList($userId: Int!, $page: Int!, $mediaId: Int) {
        Page(page: $page, perPage: 50) {
            pageInfo { hasNextPage }
            mediaList(userId: $userId, mediaId: $mediaId, type: MANGA, sort: [MEDIA_ID],
                      status_in: [PLANNING, CURRENT, COMPLETED]) {
                id mediaId userId status progress progressVolumes
                media { format chapters volumes title { userPreferred } }
            }
        }
    }
";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    page_info: PageInfo,
    media_list: Vec<Reading>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reading {
    id: i32,
    user_id: i64,
    media_id: i32,
    status: String,
    #[serde(deserialize_with = "Option::deserialize")]
    progress: Option<u32>,
    #[serde(deserialize_with = "Option::deserialize")]
    progress_volumes: Option<u32>,
    media: Media,
}

#[derive(Deserialize)]
struct Media {
    format: String,
    chapters: Option<u32>,
    volumes: Option<u32>,
    title: Title,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Title {
    user_preferred: String,
}

impl Reading {
    fn into_remote(self) -> Result<Remote, Failure> {
        let status = match self.status.as_str() {
            "PLANNING" => "planning",
            "CURRENT" => "reading",
            "COMPLETED" => "complete",
            _ => return Err(Failure::Invalid),
        };
        let (format, unit, count, total) = match self.media.format.as_str() {
            "NOVEL" => (
                "light_novel",
                "volume",
                self.progress_volumes,
                self.media.volumes,
            ),
            "MANGA" | "ONE_SHOT" => ("manga", "chapter", self.progress, self.media.chapters),
            _ => return Err(Failure::Invalid),
        };
        let progress = count.unwrap_or_default();
        let title = self.media.title.user_preferred.trim();
        if self.id <= 0 || self.media_id <= 0 || title.is_empty() {
            return Err(Failure::Invalid);
        }
        Ok(Remote {
            media_id: self.media_id.to_string(),
            title: title.into(),
            format: format.into(),
            unit: unit.into(),
            total: total.filter(|n| *n > 0 && *n >= progress).map(i64::from),
            status: status.into(),
            progress: i64::from(progress),
            context: json!(self.id),
        })
    }
}

pub async fn pull(client: &Client, url: &str, token: &str) -> Result<Library, Failure> {
    let viewer = graphql(client, url, token, "query { Viewer { id } }", json!({})).await?;
    let user_id = viewer["Viewer"]["id"]
        .as_i64()
        .filter(|id| *id > 0)
        .ok_or(Failure::Auth)?;
    let mut entries = Vec::new();
    let mut last_id = 0;
    for page in 1..=1000 {
        let data = graphql(
            client,
            url,
            token,
            PAGE,
            json!({"userId": user_id, "page": page}),
        )
        .await?;
        let Page {
            page_info,
            media_list,
        } = serde_json::from_value(data["Page"].clone()).map_err(|_| Failure::Invalid)?;
        if media_list.is_empty() && page_info.has_next_page {
            return Err(Failure::Invalid);
        }
        for reading in media_list {
            if reading.user_id != user_id || reading.media_id <= last_id {
                return Err(Failure::Invalid);
            }
            last_id = reading.media_id;
            if let Ok(remote) = reading.into_remote() {
                entries.push(remote);
            }
        }
        if !page_info.has_next_page {
            return Ok(Library {
                account: user_id.to_string(),
                entries,
            });
        }
    }
    Err(Failure::Invalid)
}

pub async fn push(
    client: &Client,
    url: &str,
    token: &str,
    remote: &Remote,
    status: &str,
    progress: i64,
) -> Result<(), Failure> {
    let id = remote.context.as_i64().ok_or(Failure::Invalid)?;
    save(
        client,
        url,
        token,
        Target::Existing(id),
        &remote.unit,
        status,
        progress,
    )
    .await
}

pub(super) enum Target {
    Existing(i64),
    New(i64),
}

pub(super) async fn save(
    client: &Client,
    url: &str,
    token: &str,
    target: Target,
    unit: &str,
    status: &str,
    progress: i64,
) -> Result<(), Failure> {
    let status = match status {
        "planning" => "PLANNING",
        "reading" => "CURRENT",
        "complete" => "COMPLETED",
        _ => return Err(Failure::Invalid),
    };
    let field = match unit {
        "chapter" => "progress",
        "volume" => "progressVolumes",
        _ => return Err(Failure::Invalid),
    };
    let (key, id) = match target {
        Target::Existing(id) => ("id", id),
        Target::New(id) => ("mediaId", id),
    };
    if !(1..=i64::from(i32::MAX)).contains(&id) || !(0..=i64::from(i32::MAX)).contains(&progress) {
        return Err(Failure::Invalid);
    }
    let mutation = format!(
        "mutation UpdateReading(${key}: Int!, $status: MediaListStatus!, ${field}: Int!) {{
            SaveMediaListEntry({key}: ${key}, status: $status, {field}: ${field}) {{ {key} status {field} }}
        }}"
    );
    let variables = json!({(key): id, "status": status, (field): progress});
    let data = graphql(client, url, token, &mutation, variables).await?;
    let saved = &data["SaveMediaListEntry"];
    if saved[key] != id || saved["status"] != status || saved[field] != progress {
        return Err(Failure::Invalid);
    }
    Ok(())
}

pub(super) async fn current(
    client: &Client,
    url: &str,
    token: &str,
    account: i64,
    remote: &Remote,
) -> Result<Option<Remote>, Failure> {
    let id = remote
        .media_id
        .parse::<i32>()
        .map_err(|_| Failure::Invalid)?;
    let data = graphql(
        client,
        url,
        token,
        PAGE,
        json!({"userId":account,"mediaId":id,"page":1}),
    )
    .await?;
    let page: Page = serde_json::from_value(data["Page"].clone()).map_err(|_| Failure::Invalid)?;
    page.media_list
        .into_iter()
        .find(|row| row.user_id == account && row.media_id == id)
        .map(Reading::into_remote)
        .transpose()
}

pub(super) async fn absent(
    client: &Client,
    url: &str,
    token: &str,
    account: i64,
    media: i64,
) -> Result<bool, Failure> {
    let query = "query Membership($userId: Int!, $mediaId: Int!) {
        Viewer { id }
        Page(page:1,perPage:1) { mediaList(userId:$userId, mediaId:$mediaId) { id } }
    }";
    let data = graphql(
        client,
        url,
        token,
        query,
        json!({"userId":account,"mediaId":media}),
    )
    .await?;
    if data["Viewer"]["id"] != account {
        return Err(Failure::Auth);
    }
    data["Page"]["mediaList"]
        .as_array()
        .map(Vec::is_empty)
        .ok_or(Failure::Invalid)
}
