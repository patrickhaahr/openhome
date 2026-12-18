mod history;
mod snapshot;

#[cfg(test)]
mod tests;

use std::time::Duration;

use reqwest::{
    RequestBuilder,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep_until},
};

use super::{Action, Episode, Failure, MediaKind, Providers, Remote};
use crate::services::upstream::{USER_AGENT, bounded_body};

const TRAKT: &str = "https://api.trakt.tv";

pub(super) struct Client {
    http: reqwest::Client,
    base: String,
}

async fn pace(write: bool) {
    static READ: Mutex<Option<Instant>> = Mutex::const_new(None);
    static WRITE: Mutex<Option<Instant>> = Mutex::const_new(None);
    let (gate, ms) = if write { (&WRITE, 1050) } else { (&READ, 320) };
    let mut next = gate.lock().await;
    if let Some(at) = *next {
        sleep_until(at).await;
    }
    *next = Some(Instant::now() + Duration::from_millis(ms));
}

impl Client {
    pub(super) fn new(
        providers: &Providers,
        mut token: String,
        client_id: String,
    ) -> Result<Self, Failure> {
        let mut headers = HeaderMap::new();
        token.insert_str(0, "Bearer ");
        let mut bearer = HeaderValue::try_from(token).map_err(|_| Failure::Auth)?;
        bearer.set_sensitive(true);
        headers.insert(AUTHORIZATION, bearer);
        headers.insert(
            "trakt-api-key",
            HeaderValue::try_from(client_id).map_err(|_| Failure::Auth)?,
        );
        headers.insert("trakt-api-version", HeaderValue::from_static("2"));
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| Failure::Invalid)?;
        Ok(Self {
            http,
            base: providers
                .fixture_base()
                .map_or_else(|| TRAKT.into(), |base| format!("{base}/trakt")),
        })
    }

    async fn request(
        &self,
        request: RequestBuilder,
        write: Option<Action>,
    ) -> Result<(HeaderMap, Vec<u8>), Failure> {
        if self.base == TRAKT {
            pace(write.is_some()).await;
        }
        let lost = match write {
            Some(Action::Movie | Action::Episode(_)) => Failure::Uncertain,
            _ => Failure::Retry(0),
        };
        let response = request.send().await.map_err(|_| lost)?;
        let headers = response.headers().clone();
        let delay = headers
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        match response.status().as_u16() {
            401 | 403 => return Err(Failure::Auth),
            420 => return Err(Failure::Limit),
            429 => return Err(Failure::Retry(delay.unwrap_or(60).max(1))),
            408 | 500..=599 => {
                return Err(if lost == Failure::Uncertain {
                    lost
                } else {
                    Failure::Retry(delay.unwrap_or(0))
                });
            }
            200 | 201 => (),
            _ => return Err(Failure::Invalid),
        }
        let bytes = bounded_body(response, 16 * 1024 * 1024)
            .await
            .map_err(|_| lost)?;
        Ok((headers, bytes))
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Failure> {
        let (_, bytes) = self
            .request(self.http.get(format!("{}{path}", self.base)), None)
            .await?;
        serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)
    }

    async fn pages<T: DeserializeOwned>(
        &self,
        path: &str,
        limit: usize,
        extra: &str,
    ) -> Result<Vec<T>, Failure> {
        let mut rows = Vec::new();
        let mut counts = None;
        let mut bytes_read = 0;
        for page in 1..=512 {
            let url = format!("{}{path}?page={page}&limit={limit}{extra}", self.base);
            let (headers, bytes) = self.request(self.http.get(url), None).await?;
            bytes_read += bytes.len();
            let current = header_number(&headers, "x-pagination-page")?;
            let pages = header_number(&headers, "x-pagination-page-count")?;
            let total = header_number(&headers, "x-pagination-item-count")?;
            if current != page
                || pages > 512
                || total > 128_000
                || bytes_read > 64 * 1024 * 1024
                || counts.is_some_and(|expected| expected != (pages, total))
            {
                return Err(Failure::Invalid);
            }
            counts = Some((pages, total));
            let batch: Vec<T> = serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)?;
            if batch.len() > limit
                || (batch.is_empty() && total > 0)
                || rows.len() + batch.len() > total
            {
                return Err(Failure::Invalid);
            }
            rows.extend(batch);
            if page >= pages {
                return if rows.len() == total && (pages > 0 || total == 0) {
                    Ok(rows)
                } else {
                    Err(Failure::Invalid)
                };
            }
        }
        Err(Failure::Invalid)
    }

    pub(super) async fn account(&self) -> Result<String, Failure> {
        let settings: Value = self.get("/users/settings").await?;
        settings["user"]["ids"]["uuid"]
            .as_str()
            .filter(|id| {
                !id.trim().is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
            })
            .map(str::to_owned)
            .ok_or(Failure::Invalid)
    }

    pub(super) async fn push(
        &self,
        kind: MediaKind,
        tmdb: i64,
        action: Action,
    ) -> Result<(), Failure> {
        if tmdb <= 0 {
            return Err(Failure::Invalid);
        }
        let ids = json!({"tmdb":tmdb});
        let (path, body, result) = match (kind, action) {
            (_, Action::Plan | Action::Unplan) => {
                let key = collection(kind);
                let path = if action == Action::Plan {
                    "watchlist"
                } else {
                    "watchlist/remove"
                };
                (path, json!({(key): [{"ids":ids}]}), key)
            }
            (MediaKind::Movie, Action::Movie) => (
                "history",
                json!({"movies":[{"ids":ids,"watched_at":"unknown"}]}),
                "movies",
            ),
            (MediaKind::Series, Action::Episode(ep)) if valid(ep) => (
                "history",
                json!({"shows":[{"ids":ids,"seasons":[{"number":ep.season,"episodes":[{"number":ep.episode,"watched_at":"unknown"}]}]}]}),
                "episodes",
            ),
            _ => return Err(Failure::Invalid),
        };
        let request = self
            .http
            .post(format!("{}/sync/{path}", self.base))
            .json(&body);
        let (_, bytes) = self.request(request, Some(action)).await?;
        let response: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::Uncertain)?;
        let count = if action == Action::Unplan {
            "deleted"
        } else {
            "added"
        };
        match response[count][result].as_u64() {
            Some(1) => Ok(()),
            Some(0) if action == Action::Plan && response["existing"][result] == 1 => Ok(()),
            Some(0)
                if action == Action::Unplan
                    && response["not_found"][result]
                        .as_array()
                        .is_some_and(Vec::is_empty) =>
            {
                Ok(())
            }
            Some(0) => Err(Failure::Invalid),
            _ => Err(Failure::Uncertain),
        }
    }
}

fn header_number(headers: &HeaderMap, name: &str) -> Result<usize, Failure> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or(Failure::Invalid)
}

fn collection(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Movie => "movies",
        MediaKind::Series => "shows",
    }
}

fn valid(ep: Episode) -> bool {
    (1..=65535).contains(&ep.season) && (1..=65535).contains(&ep.episode)
}
