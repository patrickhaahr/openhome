use std::time::Duration;

use super::super::providers::{Failure, Providers};
use crate::{
    error::{AppError, Result},
    services::{
        request::text,
        upstream::{USER_AGENT, bounded_body},
    },
};
use reqwest::{Client, header::HeaderMap};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use url::Url;

pub(in crate::services::reading) fn identity(issue: &Value) -> Option<(String, i64, String)> {
    let series = &issue["series"];
    let year = series["year_began"].as_i64()?;
    if !(1..=9999).contains(&year) {
        return None;
    }
    let title = text(series["name"].as_str()?, "title", 500).ok()?;
    let number = text(issue["number"].as_str()?, "issue", 80).ok()?;
    Some((title, year, number))
}

fn limit_until(headers: &HeaderMap) -> u64 {
    let seconds = |name: &str| headers.get(name)?.to_str().ok()?.parse::<u64>().ok();
    ["burst", "sustained"]
        .into_iter()
        .filter(|scope| seconds(&format!("x-ratelimit-{scope}-remaining")) == Some(0))
        .filter_map(|scope| seconds(&format!("x-ratelimit-{scope}-reset")))
        .max()
        .unwrap_or_default()
}

pub(in crate::services::reading) async fn request(
    client: &Client,
    url: Url,
    token: &str,
) -> std::result::Result<Value, Failure> {
    static RESET: Mutex<u64> = Mutex::const_new(0);
    let mut limit = if url.host_str() == Some("metron.cloud") {
        Some(RESET.lock().await)
    } else {
        None
    };
    let now = chrono::Utc::now().timestamp().unsigned_abs();
    if let Some(&reset) = limit.as_deref().filter(|&&reset| reset > now) {
        return Err(Failure::Retry(reset - now));
    }
    let response = client
        .get(url)
        .bearer_auth(token.trim())
        .send()
        .await
        .map_err(|_| Failure::Retry(60))?;
    let delay = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    if let Some(mut reset) = limit.take() {
        *reset = limit_until(response.headers());
        if response.status().as_u16() == 429 {
            *reset = (*reset).max(
                chrono::Utc::now()
                    .timestamp()
                    .unsigned_abs()
                    .saturating_add(delay),
            );
        }
    }
    match response.status().as_u16() {
        401 | 403 => return Err(Failure::Auth),
        429 | 500..=599 => return Err(Failure::Retry(delay)),
        200 => (),
        _ => return Err(Failure::Invalid),
    }
    let bytes = bounded_body(response, 1024 * 1024)
        .await
        .map_err(|_| Failure::Invalid)?;
    serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)
}

fn unavailable() -> AppError {
    AppError::ServiceUnavailable("Metron is unavailable, you can still add a comic manually".into())
}

pub(in crate::services::reading) fn search_url(endpoint: &str, query: &str) -> Result<Url> {
    let mut url = Url::parse(endpoint).map_err(|_| unavailable())?;
    let query = query.trim();
    let (series, issue) = match query.rsplit_once('#') {
        Some((series, issue)) => (series.trim(), Some(issue.trim())),
        None => (query, None),
    };
    let (name, year) = match series.strip_suffix(')').and_then(|s| s.rsplit_once('(')) {
        Some((name, year)) if year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) => {
            (name.trim(), Some(year))
        }
        _ => (series, None),
    };
    if name.is_empty()
        || name.chars().count() > 500
        || issue.is_some_and(|s| s.is_empty() || s.chars().count() > 80)
    {
        return Err(AppError::Validation(
            "Enter a series, optionally followed by (year) and #issue".into(),
        ));
    }
    url.query_pairs_mut().append_pair("series_name", name);
    if let Some(year) = year {
        url.query_pairs_mut().append_pair("series_year_began", year);
    }
    if let Some(issue) = issue {
        url.query_pairs_mut().append_pair("number", issue);
    }
    Ok(url)
}

pub async fn metron(providers: &Providers, owner: &str, query: &str) -> Result<Value> {
    let (endpoint, token) = providers
        .credentials(owner, "metron")
        .map_err(|_| unavailable())?;
    let url = search_url(&endpoint, query)?;
    let client = Client::builder()
        .user_agent(USER_AGENT)
        .retry(reqwest::retry::never())
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| unavailable())?;
    let page = request(&client, url, token)
        .await
        .map_err(|_| unavailable())?;
    let results = page["results"]
        .as_array()
        .ok_or_else(unavailable)?
        .iter()
        .filter_map(identity)
        .map(|(title, year, number)| json!({"title":title,"year":year,"issue":number}))
        .collect();
    Ok(Value::Array(results))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path, query_param},
    };

    #[test]
    fn both_counters_must_reset_before_the_next_request() {
        let mut headers = HeaderMap::new();
        headers.insert("X-RateLimit-Burst-Remaining", "0".parse().unwrap());
        headers.insert("X-RateLimit-Burst-Reset", "30".parse().unwrap());
        headers.insert("X-RateLimit-Sustained-Remaining", "1".parse().unwrap());
        headers.insert("X-RateLimit-Sustained-Reset", "8000".parse().unwrap());
        assert_eq!(limit_until(&headers), 30);
        headers.insert("X-RateLimit-Sustained-Remaining", "0".parse().unwrap());
        assert_eq!(limit_until(&headers), 8000);
    }

    #[tokio::test]
    async fn lookup_encodes_filters_and_preserves_issue_numbers() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/metron/"))
            .and(header("Authorization", "Bearer fixture"))
            .and(query_param("series_name", "North & South"))
            .and(query_param("series_year_began", "2013"))
            .and(query_param("number", "29.1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "results":[{"series":{"name":"North & South","year_began":2013},
                "number":"29.1","image":"unused"}]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let result = metron(
            &Providers::fixture(&server.uri()),
            "a",
            "North & South (2013) #29.1",
        )
        .await
        .unwrap();
        assert_eq!(
            result,
            json!([{"title":"North & South","year":2013,"issue":"29.1"}])
        );
    }

    #[tokio::test]
    async fn failures_do_not_leak_provider_messages_or_retry() {
        let server = MockServer::start().await;
        Mock::given(path("/metron/"))
            .and(query_param("number", "Annual"))
            .respond_with(ResponseTemplate::new(429).set_body_string("private message"))
            .expect(1)
            .mount(&server)
            .await;
        let error = metron(&Providers::fixture(&server.uri()), "a", "Stars #Annual")
            .await
            .unwrap_err();
        assert!(!error.to_string().contains("private message"));
        assert!(matches!(error, AppError::ServiceUnavailable(_)));
    }
}
