use std::collections::{HashMap, HashSet};
use std::time::Duration;

use futures_util::{StreamExt, TryStreamExt, stream};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{SqlitePool, types::Json};
use tokio::{sync::Mutex, time};
use uuid::Uuid;

use super::{
    request::text,
    tmdb::{MediaMetadata, TmdbService},
    watchlist::{MediaKind, WatchlistError, today},
};

#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    csv: String,
    apply: bool,
}

#[derive(Deserialize)]
struct ExportRow {
    #[serde(rename = "Const")]
    imdb_id: String,
    #[serde(rename = "Title")]
    title: String,
    #[serde(rename = "Title Type")]
    category: String,
}

impl ExportRow {
    fn kind(&self) -> Option<MediaKind> {
        match self.category.to_ascii_lowercase().as_str() {
            "movie" | "tv movie" | "tvmovie" | "short" | "video" | "tv special" | "tvspecial" => {
                Some(MediaKind::Movie)
            }
            "tv series" | "tvseries" | "tv mini series" | "tv mini-series" | "tvminiseries" => {
                Some(MediaKind::Series)
            }
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum State {
    Ready,
    Duplicate,
    Unsupported,
    Unmatched,
    Added,
}

#[derive(Serialize, Deserialize)]
struct Row {
    title: String,
    imdb_id: String,
    kind: String,
    tmdb_id: Option<i64>,
    state: State,
}

#[derive(Serialize, Deserialize)]
struct Selection {
    rows: Vec<Row>,
    plans: Vec<(usize, MediaMetadata)>,
}

#[derive(Serialize)]
pub struct Report {
    rows: Vec<Row>,
    added: usize,
}

fn parse(input: &str) -> Result<Vec<ExportRow>, WatchlistError> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(input.as_bytes());
    let mut titles = Vec::new();
    for row in reader.deserialize::<ExportRow>() {
        if titles.len() == 500 {
            return Err(WatchlistError::Validation(
                "Preview up to 500 IMDb titles at a time".into(),
            ));
        }
        let title = row.map_err(|_| {
            WatchlistError::Validation(
                "Use an IMDb Watchlist CSV with Const, Title and Title Type columns".into(),
            )
        })?;
        text(&title.title, "Title", 500).map_err(WatchlistError::Validation)?;
        if !title.imdb_id.strip_prefix("tt").is_some_and(|digits| {
            (7..=12).contains(&digits.len()) && digits.bytes().all(|c| c.is_ascii_digit())
        }) {
            return Err(WatchlistError::Validation(
                "Invalid IMDb title identifier in Const".into(),
            ));
        }
        titles.push(title);
    }
    if titles.is_empty() {
        return Err(WatchlistError::Validation(
            "The IMDb Watchlist CSV is empty".into(),
        ));
    }
    Ok(titles)
}

async fn pace() {
    static NEXT: Mutex<Option<time::Instant>> = Mutex::const_new(None);
    let mut next = NEXT.lock().await;
    if let Some(deadline) = *next {
        time::sleep_until(deadline).await;
    }
    *next = Some(time::Instant::now() + Duration::from_millis(40));
}

async fn preview(
    db: &SqlitePool,
    owner: &str,
    provider: &TmdbService,
    titles: Vec<ExportRow>,
) -> Result<Selection, WatchlistError> {
    let lookups: HashSet<_> = titles
        .iter()
        .filter_map(|title| Some((title.imdb_id.clone(), title.kind()?)))
        .collect();
    let matches: HashMap<_, _> = stream::iter(lookups)
        .map(|(id, kind)| async move {
            pace().await;
            let metadata = provider.by_imdb_id(&id, kind).await?;
            Ok::<_, WatchlistError>(((id, kind), metadata))
        })
        .buffer_unordered(4)
        .try_collect()
        .await?;
    let mut known: HashSet<(MediaKind, i64)> = sqlx::query_as(
        "SELECT kind,tmdb_id FROM watchlist_entries WHERE owner_id=? AND tmdb_id IS NOT NULL",
    )
    .bind(owner)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let mut rows = Vec::new();
    let mut plans = Vec::new();
    for title in titles {
        let kind = title.kind();
        let mut row = Row {
            kind: match kind {
                Some(MediaKind::Movie) => "movie",
                Some(MediaKind::Series) => "series",
                None => "unsupported",
            }
            .into(),
            imdb_id: title.imdb_id,
            title: title.title,
            tmdb_id: None,
            state: State::Unsupported,
        };
        if let Some(kind) = kind {
            let key = (row.imdb_id.clone(), kind);
            if let Some(Some(metadata)) = matches.get(&key) {
                row.title.clone_from(&metadata.title);
                row.tmdb_id = Some(metadata.tmdb_id);
                if known.insert((kind, metadata.tmdb_id)) {
                    row.state = State::Ready;
                    plans.push((rows.len(), metadata.clone()));
                } else {
                    row.state = State::Duplicate;
                }
            } else {
                row.state = State::Unmatched;
            }
        }
        rows.push(row);
    }
    Ok(Selection { rows, plans })
}

async fn apply(db: &SqlitePool, owner: &str, digest: &[u8]) -> Result<Report, WatchlistError> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Json(mut selection) = sqlx::query_scalar::<_, Json<Selection>>(
        "SELECT selection FROM imdb_previews WHERE owner_id=? AND digest=? AND expires_at>unixepoch()"
    ).bind(owner).bind(digest).fetch_optional(&mut *tx).await?
        .ok_or_else(|| WatchlistError::Conflict("Preview this CSV again before importing it".into()))?;
    let mut added = 0;
    let date = today();
    if selection.plans.is_empty() {
        for row in &mut selection.rows {
            if row.state == State::Added {
                row.state = State::Duplicate;
            }
        }
        tx.commit().await?;
        return Ok(Report {
            rows: selection.rows,
            added,
        });
    }
    for (index, plan) in selection.plans.drain(..) {
        let inserted = sqlx::query(
            "INSERT INTO watchlist_entries (id,owner_id,kind,title,date_added,tmdb_id,overview,poster_path,release_date)
             VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT(owner_id,kind,tmdb_id) WHERE tmdb_id IS NOT NULL DO NOTHING",
        ).bind(Uuid::new_v4().to_string()).bind(owner).bind(plan.kind).bind(plan.title)
            .bind(&date).bind(plan.tmdb_id).bind(plan.overview).bind(plan.poster_path).bind(plan.release_date)
            .execute(&mut *tx).await?.rows_affected();
        selection.rows[index].state = if inserted == 1 {
            added += 1;
            State::Added
        } else {
            State::Duplicate
        };
    }
    sqlx::query("UPDATE imdb_previews SET selection=? WHERE owner_id=?")
        .bind(Json(&selection))
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Report {
        rows: selection.rows,
        added,
    })
}

pub async fn import(
    db: &SqlitePool,
    owner: &str,
    provider: Option<&TmdbService>,
    request: Import,
) -> Result<Report, WatchlistError> {
    if request.csv.len() > 1024 * 1024 {
        return Err(WatchlistError::Validation(
            "IMDb CSV must be at most 1 MiB".into(),
        ));
    }
    if sqlx::query("SELECT id FROM household_users WHERE id=?")
        .bind(owner)
        .fetch_optional(db)
        .await?
        .is_none()
    {
        return Err(WatchlistError::NotFound("Household User not found".into()));
    }
    let digest = Sha256::digest(request.csv.as_bytes());
    if request.apply {
        return apply(db, owner, &digest).await;
    }
    let titles = parse(&request.csv)?;
    let selection = time::timeout(
        Duration::from_secs(75),
        preview(
            db,
            owner,
            provider.ok_or(WatchlistError::ProviderUnavailable)?,
            titles,
        ),
    )
    .await
    .map_err(|_| WatchlistError::ProviderUnavailable)??;
    sqlx::query("DELETE FROM imdb_previews WHERE expires_at<=unixepoch()")
        .execute(db)
        .await?;
    sqlx::query(
        "INSERT INTO imdb_previews(owner_id,digest,expires_at,selection) VALUES (?,?,unixepoch()+900,?)
         ON CONFLICT(owner_id) DO UPDATE SET digest=excluded.digest,expires_at=excluded.expires_at,selection=excluded.selection",
    ).bind(owner).bind(&digest[..]).bind(Json(&selection)).execute(db).await?;
    Ok(Report {
        rows: selection.rows,
        added: 0,
    })
}
