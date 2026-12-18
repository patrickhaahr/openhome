use std::time::Duration;

use reqwest::Client;
use serde_json::{Value, json};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep_until},
};

use super::{ANILIST, Failure, HARDCOVER};
use crate::services::upstream::bounded_body;

async fn pace(url: &str) {
    static MANGA: Mutex<Option<Instant>> = Mutex::const_new(None);
    static BOOKS: Mutex<Option<Instant>> = Mutex::const_new(None);
    let (gate, ms) = match url {
        ANILIST => (&MANGA, 2100),
        HARDCOVER => (&BOOKS, 1100),
        _ => return,
    };
    let mut next = gate.lock().await;
    if let Some(at) = *next {
        sleep_until(at).await;
    }
    *next = Some(Instant::now() + Duration::from_millis(ms));
}

pub(super) async fn graphql(
    client: &Client,
    url: &str,
    token: &str,
    query: &str,
    variables: Value,
) -> Result<Value, Failure> {
    pace(url).await;
    let response = client
        .post(url)
        .bearer_auth(token)
        .json(&json!({"query":query,"variables":variables}))
        .send()
        .await
        .map_err(|_| Failure::Retry(60))?;
    let delay = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    match response.status().as_u16() {
        401 | 403 => return Err(Failure::Auth),
        429 | 500..=599 => return Err(Failure::Retry(delay)),
        200 => (),
        _ => return Err(Failure::Invalid),
    }
    let bytes = bounded_body(response, 2 * 1024 * 1024)
        .await
        .map_err(|_| Failure::Invalid)?;
    let mut value: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)?;
    if let Some(error) = value["errors"].as_array().and_then(|errors| errors.first()) {
        return Err(match error["status"].as_u64() {
            Some(401 | 403) => Failure::Auth,
            Some(429) => Failure::Retry(delay),
            _ => Failure::Invalid,
        });
    }
    value
        .get_mut("data")
        .filter(|d| d.is_object())
        .map(Value::take)
        .ok_or(Failure::Invalid)
}
