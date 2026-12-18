use reqwest::Client;
use serde_json::{Value, json};

use super::super::{Failure, graphql};
use super::Record;

#[cfg(test)]
mod tests;

const SUMMARY: &str = r"
    fragment ReadingSummary on Media {
        id format chapters volumes status(version: 2)
        title { userPreferred romaji english native }
        startDate { year month day }
        coverImage { extraLarge large medium }
        staff(perPage: $staffLimit) { edges { role node { name { full } } } }
    }
";

const SEARCH: &str = r"
    query CatalogSearch($q: String!, $staffLimit: Int = 5) {
        Page(page: 1, perPage: 10) {
            media(search: $q, type: MANGA, sort: [SEARCH_MATCH]) { ...ReadingSummary }
        }
    }
";

const DETAIL: &str = r"
    query CatalogDetail($id: Int!, $staffLimit: Int = 25) {
        Media(id: $id, type: MANGA) {
            ...ReadingSummary
            description(asHtml: true) bannerImage genres averageScore
            tags { name isGeneralSpoiler isMediaSpoiler }
            relations { edges { relationType(version: 3) node {
                id title { userPreferred romaji english native }
            } } }
        }
    }
";

pub(super) async fn search(
    client: &Client,
    url: &str,
    token: &str,
    q: &str,
) -> Result<Vec<Record>, Failure> {
    let query = format!("{SEARCH}{SUMMARY}");
    let data = graphql(client, url, token, &query, json!({"q": q})).await?;
    let works = data["Page"]["media"].as_array().ok_or(Failure::Invalid)?;
    Ok(works.iter().filter_map(record).collect())
}

pub(super) async fn detail(
    client: &Client,
    url: &str,
    token: &str,
    id: i64,
    edition: Option<i64>,
) -> Result<Record, Failure> {
    if edition.is_some() || !(1..=i64::from(i32::MAX)).contains(&id) {
        return Err(Failure::Invalid);
    }
    let query = format!("{DETAIL}{SUMMARY}");
    let data = graphql(client, url, token, &query, json!({"id": id})).await?;
    if data["Media"]["id"] != id {
        return Err(Failure::Invalid);
    }
    record(&data["Media"]).ok_or(Failure::Invalid)
}

fn title(media: &Value) -> Option<&str> {
    ["userPreferred", "romaji", "english", "native"]
        .into_iter()
        .filter_map(|key| media["title"][key].as_str())
        .map(str::trim)
        .find(|name| !name.is_empty())
}

fn release_date(date: &Value) -> Option<String> {
    let year = date["year"].as_u64().filter(|y| (1..=9999).contains(y))?;
    let mut result = format!("{year:04}");
    if let Some(month @ 1..=12) = date["month"].as_u64() {
        result = format!("{result}-{month:02}");
        if let Some(day @ 1..=31) = date["day"].as_u64() {
            result = format!("{result}-{day:02}");
        }
    }
    Some(result)
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn record(media: &Value) -> Option<Record> {
    let (format, unit) = match media["format"].as_str()? {
        "NOVEL" => ("light_novel", "volume"),
        "MANGA" | "ONE_SHOT" => ("manga", "chapter"),
        _ => return None,
    };
    let id = media["id"]
        .as_i64()
        .filter(|n| (1..=i64::from(i32::MAX)).contains(n))?;
    let mut work = Record {
        provider: "anilist".into(),
        external_id: id.to_string(),
        title: title(media)?.to_owned(),
        format: format.into(),
        unit: unit.into(),
        chapters: media["chapters"].as_i64().filter(|n| *n > 0),
        volumes: media["volumes"].as_i64().filter(|n| *n > 0),
        publishing_status: media["status"].as_str().map(|s| s.replace('_', " ")),
        release_date: release_date(&media["startDate"]),
        cover_url: ["extraLarge", "large", "medium"]
            .into_iter()
            .filter_map(|k| media["coverImage"][k].as_str())
            .find(|url| !url.is_empty())
            .map(str::to_owned),
        banner_url: media["bannerImage"].as_str().map(str::to_owned),
        synopsis: media["description"].as_str().map(str::to_owned),
        score: media["averageScore"]
            .as_f64()
            .filter(|n| (0.0..=100.0).contains(n)),
        genres: items(&media["genres"])
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        tags: items(&media["tags"])
            .filter(|t| t["isGeneralSpoiler"] != true && t["isMediaSpoiler"] != true)
            .filter_map(|t| t["name"].as_str().map(str::to_owned))
            .collect(),
        relations: items(&media["relations"]["edges"])
            .filter_map(|edge| {
                let relation = edge["relationType"].as_str()?.replace('_', " ");
                let node = &edge["node"];
                let name = title(node)?;
                let id = node["id"].as_i64().filter(|n| *n > 0)?;
                Some(format!("{relation} · {name} (AniList {id})"))
            })
            .collect(),
        ..Record::default()
    };
    for edge in items(&media["staff"]["edges"]) {
        let Some(name) = edge["node"]["name"]["full"].as_str() else {
            continue;
        };
        let role = edge["role"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        for word in role.split(|c: char| !c.is_ascii_alphabetic()) {
            let names = match word {
                "story" | "author" | "writer" | "writing" | "script" => &mut work.authors,
                "art" | "artist" | "illustration" | "illustrations" | "illustrator" => {
                    &mut work.artists
                }
                _ => continue,
            };
            if !names.iter().any(|n| n == name) {
                names.push(name.into());
            }
        }
    }
    Some(work)
}
