use super::{super::Failure, Record};
use crate::services::reading::imports::metron::{identity, request, search_url};
use reqwest::Client;
use serde_json::Value;
use url::Url;

pub(super) async fn search(
    client: &Client,
    url: &str,
    token: &str,
    q: &str,
) -> Result<Vec<Record>, Failure> {
    let url = search_url(url, q).map_err(|_| Failure::Invalid)?;
    let page = request(client, url, token).await?;
    Ok(page["results"]
        .as_array()
        .ok_or(Failure::Invalid)?
        .iter()
        .filter_map(record)
        .collect())
}

pub(super) async fn detail(
    client: &Client,
    url: &str,
    token: &str,
    id: i64,
    edition: Option<i64>,
) -> Result<Record, Failure> {
    if id <= 0 || edition.is_some() {
        return Err(Failure::Invalid);
    }
    let url = Url::parse(&format!("{url}{id}/")).map_err(|_| Failure::Invalid)?;
    let issue = request(client, url, token).await?;
    if issue["id"].as_i64() != Some(id) {
        return Err(Failure::Invalid);
    }
    record(&issue).ok_or(Failure::Invalid)
}

fn names(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["name"].as_str().map(str::to_owned))
        .collect()
}

fn synopsis(issue: &Value) -> Option<String> {
    let mut description = issue["desc"].as_str()?.trim().to_owned();
    if description.is_empty() {
        return None;
    }
    for source in issue["attribution"].as_array().into_iter().flatten() {
        if let Some(name) = source["source"].as_str() {
            description.push_str("\nSource: ");
            description.push_str(name);
            if let Some(url) = source["url"]
                .as_str()
                .filter(|url| url.starts_with("https://"))
            {
                description.push(' ');
                description.push_str(url);
            }
        }
    }
    Some(description)
}

fn record(issue: &Value) -> Option<Record> {
    let external_id = issue["id"].as_i64().filter(|id| *id > 0)?.to_string();
    let (title, year, number) = identity(issue)?;
    let mut authors = Vec::new();
    let mut artists = Vec::new();
    for credit in issue["credits"].as_array().into_iter().flatten() {
        let Some(creator) = credit["creator"].as_str() else {
            continue;
        };
        for role in names(&credit["role"]) {
            let group = match role.to_ascii_lowercase().as_str() {
                "writer" | "story" | "script" | "plotter" | "scripter" => &mut authors,
                "artist" | "illustrator" | "penciler" | "penciller" | "inker" | "colorist"
                | "colourist" | "cover" | "cover artist" | "pencils" | "inks" => &mut artists,
                _ => continue,
            };
            if !group.iter().any(|name| name == creator) {
                group.push(creator.to_owned());
            }
        }
    }
    Some(Record {
        provider: "metron".into(),
        external_id,
        series: Some(title.clone()),
        title,
        format: "comic".into(),
        unit: "issue".into(),
        year: Some(year),
        issue: Some(number),
        cover_url: issue["image"].as_str().map(str::to_owned),
        synopsis: synopsis(issue),
        publisher: issue["publisher"]["name"].as_str().map(str::to_owned),
        release_date: issue["store_date"].as_str().map(str::to_owned),
        authors,
        artists,
        characters: names(&issue["characters"]),
        arcs: names(&issue["arcs"]),
        genres: names(&issue["series"]["genres"]),
        pages: issue["page_count"].as_i64().filter(|n| *n > 0),
        score: issue["average_rating"].as_f64(),
        isbn: issue["isbn"].as_str().map(str::to_owned),
        ..Record::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path, query_param},
    };

    #[tokio::test]
    async fn search_then_load_issue_credits_and_attribution() {
        let server = MockServer::start().await;
        let client = Client::new();
        let base = format!("{}/issue/", server.uri());
        let mut issue = json!({"id":8,"series":{"name":"Orbit","year_began":2010},"number":"1A","image":"https://static.metron.cloud/media/issue/8.jpg"});
        Mock::given(method("GET"))
            .and(path("/issue/"))
            .and(query_param("series_name", "Orbit"))
            .and(query_param("number", "1A"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"results":[{"id":0},issue]})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let results = search(&client, &base, "token", "Orbit #1A").await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].external_id, "8");
        assert_eq!(results[0].issue.as_deref(), Some("1A"));
        assert!(results[0].synopsis.is_none());
        issue["desc"] = json!("An adventure");
        issue["attribution"] = json!([{"source":"Publisher","url":"https://example.org/8"}]);
        issue["credits"] = json!([
            {"creator":"Sam","role":[{"name":"Writer"},{"name":"Penciller"},{"name":"Inker"}]},
            {"creator":"Alex","role":[{"name":"Editor"}]}
        ]);
        issue["characters"] = json!([{"name":"Morgan"}]);
        issue["arcs"] = json!([{"name":"Liftoff"}]);
        issue["publisher"] = json!({"name":"Star Press"});
        issue["store_date"] = json!("2010-03-01");
        Mock::given(path("/issue/8/"))
            .and(header("Authorization", "Bearer token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(issue))
            .expect(1)
            .mount(&server)
            .await;
        let result = detail(&client, &base, "token", 8, None).await.unwrap();
        assert_eq!(result.authors, ["Sam"]);
        assert_eq!(result.artists, ["Sam"]);
        assert_eq!(result.characters, ["Morgan"]);
        assert_eq!(result.arcs, ["Liftoff"]);
        assert_eq!(result.publisher.as_deref(), Some("Star Press"));
        assert_eq!(result.release_date.as_deref(), Some("2010-03-01"));
        assert_eq!(result.cover_url, results[0].cover_url);
        assert!(
            result
                .synopsis
                .unwrap()
                .contains("Publisher https://example.org/8")
        );
    }

    #[tokio::test]
    async fn rejects_mismatched_issue_and_honors_retry_after() {
        let server = MockServer::start().await;
        let base = format!("{}/issue/", server.uri());
        Mock::given(path("/issue/8/"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({"id":9,"series":{"name":"Orbit","year_began":2010},"number":"1A"}),
            ))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(path("/issue/9/"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "300"))
            .expect(1)
            .mount(&server)
            .await;
        let client = Client::new();
        assert!(matches!(
            detail(&client, &base, "token", 8, None).await,
            Err(Failure::Invalid)
        ));
        assert!(matches!(
            detail(&client, &base, "token", 9, None).await,
            Err(Failure::Retry(300))
        ));
    }
}
