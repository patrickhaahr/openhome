use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::{Client, Episode, Failure, MediaKind, Remote, collection, valid};

#[derive(Deserialize)]
struct Item {
    movie: Option<Media>,
    show: Option<Media>,
    plays: Option<u64>,
    last_watched_at: Option<String>,
    seasons: Option<Vec<Season<Watch>>>,
}

#[derive(Deserialize)]
struct Media {
    ids: Ids,
    title: String,
    status: Option<String>,
    aired_episodes: Option<usize>,
}

#[derive(Deserialize)]
struct Ids {
    tmdb: Option<i64>,
    trakt: Option<i64>,
}

#[derive(Deserialize)]
struct Season<T> {
    number: i64,
    episodes: Vec<T>,
}

#[derive(Deserialize)]
struct Watch {
    number: i64,
    plays: u64,
}

#[derive(Deserialize)]
struct Progress {
    aired: usize,
    completed: usize,
    seasons: Vec<Season<Coverage>>,
}

#[derive(Deserialize)]
struct Coverage {
    number: i64,
    completed: bool,
}

impl Item {
    fn media(&self, kind: MediaKind) -> Result<&Media, Failure> {
        match (kind, &self.movie, &self.show) {
            (MediaKind::Movie, Some(media), None) | (MediaKind::Series, None, Some(media)) => {
                Ok(media)
            }
            _ => Err(Failure::Invalid),
        }
    }

    fn watches(&self) -> Result<Vec<Episode>, Failure> {
        let mut episodes = BTreeSet::new();
        for season in self.seasons.as_ref().ok_or(Failure::Invalid)? {
            if season.number == 0 {
                continue;
            }
            for watched in &season.episodes {
                let episode = Episode {
                    season: season.number,
                    episode: watched.number,
                };
                if !valid(episode) {
                    return Err(Failure::Invalid);
                }
                if watched.plays > 0 {
                    episodes.insert(episode);
                }
            }
        }
        Ok(episodes.into_iter().collect())
    }

    fn date(&self) -> Option<String> {
        self.last_watched_at.as_deref().and_then(|date| {
            chrono::DateTime::parse_from_rfc3339(date)
                .ok()
                .filter(|d| d.timestamp() != 0)
                .map(|d| d.date_naive().to_string())
        })
    }
}

impl Client {
    async fn items(&self, kind: MediaKind, plans: bool) -> Result<Vec<Item>, Failure> {
        let source = if plans { "watchlist" } else { "watched" };
        let (limit, details) = if !plans && kind == MediaKind::Series {
            (100, "&extended=progress")
        } else {
            (250, "")
        };
        self.pages(
            &format!("/sync/{source}/{}", collection(kind)),
            limit,
            details,
        )
        .await
    }

    pub(in crate::services::trakt) async fn pull(&self) -> Result<Vec<Remote>, Failure> {
        let mut entries = Vec::new();
        for kind in [MediaKind::Movie, MediaKind::Series] {
            let mut rows = BTreeMap::new();
            for plans in [true, false] {
                let mut seen = BTreeSet::new();
                for item in self.items(kind, plans).await? {
                    let media = item.media(kind)?;
                    let Some(tmdb) = media.ids.tmdb.filter(|id| *id > 0) else {
                        continue;
                    };
                    if !seen.insert(tmdb) {
                        return Err(Failure::Invalid);
                    }
                    let title = media.title.trim();
                    if title.is_empty()
                        || title.chars().count() > 500
                        || title.chars().any(char::is_control)
                    {
                        return Err(Failure::Invalid);
                    }
                    let mut row = Remote {
                        kind,
                        tmdb,
                        title: title.into(),
                        planned: plans || rows.contains_key(&tmdb),
                        completed: false,
                        episodes: Vec::new(),
                        watched_at: None,
                    };
                    if !plans {
                        row.watched_at = item.date();
                        match kind {
                            MediaKind::Movie => {
                                if item.plays.ok_or(Failure::Invalid)? == 0 {
                                    continue;
                                }
                                row.completed = true;
                            }
                            MediaKind::Series => {
                                row.episodes = item.watches()?;
                                if row.episodes.is_empty() {
                                    continue;
                                }
                                row.completed = self.complete(media, &row.episodes).await?;
                            }
                        }
                    }
                    rows.insert(tmdb, row);
                }
            }
            entries.extend(rows.into_values());
        }
        Ok(entries)
    }

    async fn complete(&self, show: &Media, watched: &[Episode]) -> Result<bool, Failure> {
        let (Some(id), Some(aired)) = (show.ids.trakt, show.aired_episodes) else {
            return Ok(false);
        };
        if id <= 0 || aired == 0 || watched.len() < aired {
            return Ok(false);
        }
        let full: Media;
        let status = if let Some(status) = show.status.as_deref() {
            Some(status)
        } else {
            full = self.get(&format!("/shows/{id}?extended=full")).await?;
            if full.ids.trakt != Some(id)
                || full.ids.tmdb != show.ids.tmdb
                || full.aired_episodes != Some(aired)
            {
                return Ok(false);
            }
            full.status.as_deref()
        };
        if !matches!(status, Some("ended" | "canceled")) {
            return Ok(false);
        }
        let progress: Progress = self
            .get(&format!(
                "/shows/{id}/progress/watched?hidden=true&specials=false"
            ))
            .await?;
        if progress.aired != aired || progress.completed != aired {
            return Ok(false);
        }
        let mut covered = BTreeSet::new();
        for season in progress.seasons {
            for item in season.episodes {
                let episode = Episode {
                    season: season.number,
                    episode: item.number,
                };
                if episode.season <= 0
                    || !item.completed
                    || watched.binary_search(&episode).is_err()
                {
                    return Ok(false);
                }
                covered.insert(episode);
            }
        }
        Ok(covered.len() == aired)
    }
}
