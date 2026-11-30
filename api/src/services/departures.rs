use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use url::Url;

mod provider;

const MIN_REFRESH: chrono::Duration = chrono::Duration::minutes(15);
const MAX_REFRESH: chrono::Duration = chrono::Duration::minutes(60);
const BACKOFF: chrono::Duration = chrono::Duration::minutes(5);
const MAX_STOPS: usize = 8;
const MAX_BODY_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StopId(u32);

impl StopId {
    fn parse(value: &str) -> anyhow::Result<Self> {
        value
            .trim()
            .parse()
            .map(Self)
            .map_err(|_| anyhow::anyhow!("Invalid MOVIA_STOP_ID"))
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum DeparturesRead {
    Unavailable { reason: DeparturesUnavailable },
    Available { board: Board },
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeparturesUnavailable {
    MissingConfiguration,
    ProviderUnavailable,
}

#[derive(Clone, Serialize)]
pub struct Board {
    pub stop: Stop,
    pub fetched_at: DateTime<Utc>,
    pub departures: Vec<Departure>,
}

#[derive(Clone, Serialize)]
pub struct Stop {
    pub id: StopId,
    pub name: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Departure {
    pub line: String,
    pub destination: String,
    pub planned_at: DateTime<Utc>,
    pub expected_at: DateTime<Utc>,
}

impl Board {
    fn empty(stop: StopId, fetched_at: DateTime<Utc>) -> Self {
        Self {
            stop: Stop {
                id: stop,
                name: None,
            },
            fetched_at,
            departures: Vec::new(),
        }
    }

    fn upcoming(&self, now: DateTime<Utc>) -> Self {
        Self {
            stop: self.stop.clone(),
            fetched_at: self.fetched_at,
            departures: self
                .departures
                .iter()
                .filter(|departure| departure.expected_at >= now)
                .cloned()
                .collect(),
        }
    }

    fn next_refresh(&self) -> DateTime<Utc> {
        let earliest = self.fetched_at + MIN_REFRESH;
        let latest = self.fetched_at + MAX_REFRESH;
        match self
            .departures
            .iter()
            .rev()
            .nth(1)
            .or(self.departures.last())
        {
            Some(departure) => departure.expected_at.clamp(earliest, latest),
            None => latest,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
enum RefreshSchedule {
    #[default]
    Unattempted,
    Scheduled {
        at: DateTime<Utc>,
    },
    Backoff {
        until: DateTime<Utc>,
    },
}

impl RefreshSchedule {
    fn is_due(&self, now: DateTime<Utc>) -> bool {
        match self {
            Self::Unattempted => true,
            Self::Scheduled { at } => now >= *at,
            Self::Backoff { until } => now >= *until,
        }
    }

    fn after_fetch(result: Result<&Board, ()>, now: DateTime<Utc>) -> Self {
        match result {
            Ok(board) => Self::Scheduled {
                at: board.next_refresh(),
            },
            Err(()) => Self::Backoff {
                until: now + BACKOFF,
            },
        }
    }
}

#[derive(Default)]
struct Cache {
    board: Option<Board>,
    refresh: RefreshSchedule,
}

impl Cache {
    fn fetched_at(&self) -> Option<DateTime<Utc>> {
        self.board.as_ref().map(|board| board.fetched_at)
    }

    fn finish_refresh(&mut self, result: Result<Board, ()>, now: DateTime<Utc>) {
        match result {
            Ok(mut board) => {
                self.refresh = RefreshSchedule::after_fetch(Ok(&board), now);
                if board.stop.name.is_none() {
                    board.stop.name = self.board.take().and_then(|previous| previous.stop.name);
                }
                self.board = Some(board);
            }
            Err(()) => self.refresh = RefreshSchedule::after_fetch(Err(()), now),
        }
    }

    fn read(&self, now: DateTime<Utc>) -> DeparturesRead {
        let unavailable = DeparturesRead::Unavailable {
            reason: DeparturesUnavailable::ProviderUnavailable,
        };
        match &self.board {
            Some(board) => {
                let upcoming = board.upcoming(now);
                if upcoming.departures.is_empty()
                    && matches!(self.refresh, RefreshSchedule::Backoff { .. })
                {
                    unavailable
                } else {
                    DeparturesRead::Available { board: upcoming }
                }
            }
            None => unavailable,
        }
    }
}

#[derive(Clone)]
pub struct DeparturesService {
    client: Client,
    base: Url,
    default_stop: StopId,
    caches: Arc<Mutex<HashMap<StopId, Cache>>>,
}

impl DeparturesService {
    pub fn configure(base: Option<&str>, stop: Option<&str>) -> anyhow::Result<Option<Self>> {
        let (base, stop) = match (base, stop) {
            (None, None) => return Ok(None),
            (Some(base), Some(stop)) => (base, stop),
            _ => anyhow::bail!("Set both MOVIA_API_URL and MOVIA_STOP_ID"),
        };
        let base = Url::parse(base).map_err(|_| anyhow::anyhow!("Invalid MOVIA_API_URL"))?;
        anyhow::ensure!(
            matches!(base.scheme(), "http" | "https") && !base.cannot_be_a_base(),
            "Invalid MOVIA_API_URL"
        );
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Some(Self {
            client,
            base,
            default_stop: StopId::parse(stop)?,
            caches: Arc::new(Mutex::new(HashMap::new())),
        }))
    }

    pub async fn read(&self, stop: Option<StopId>) -> DeparturesRead {
        self.read_at(stop, Utc::now()).await
    }

    async fn read_at(&self, stop: Option<StopId>, now: DateTime<Utc>) -> DeparturesRead {
        let stop = stop.unwrap_or(self.default_stop);
        let mut caches = self.caches.lock().await;
        if !caches.contains_key(&stop) && caches.len() >= MAX_STOPS {
            let oldest = caches
                .iter()
                .min_by_key(|(_, cache)| cache.fetched_at())
                .map(|(stop, _)| *stop);
            if let Some(oldest) = oldest {
                caches.remove(&oldest);
            }
        }
        let cache = caches.entry(stop).or_default();
        if cache.refresh.is_due(now) {
            let result = self.fetch(stop, now).await;
            cache.finish_refresh(result, now);
        }
        cache.read(now)
    }

    async fn fetch(&self, stop: StopId, now: DateTime<Utc>) -> Result<Board, ()> {
        let mut url = self.base.clone();
        url.path_segments_mut()?.pop_if_empty().extend([
            "api",
            "departures",
            "stop",
            &stop.0.to_string(),
        ]);
        let response = self.client.get(url).send().await.map_err(|_| ())?;
        if response.status() == StatusCode::NO_CONTENT {
            tracing::warn!("Movia returned no departures for the requested stop");
            return Ok(Board::empty(stop, now));
        }
        let body = read_capped(response.error_for_status().map_err(|_| ())?).await?;
        let board = provider::parse_board(&body, stop, now)?;
        if board.departures.is_empty() {
            tracing::warn!("Movia returned no departures for the requested stop");
        }
        Ok(board)
    }
}

async fn read_capped(mut response: Response) -> Result<Vec<u8>, ()> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ())? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests;
