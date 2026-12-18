#[cfg(test)]
mod tests;

use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

use super::{Episode, MediaKind};
use crate::{
    AppState,
    error::{AppError, Result},
    services::{integrations::vault, reading::require_owner, tmdb::TmdbService},
};

pub fn router() -> Router<AppState> {
    Router::new().nest(
        "/api/household-users/{owner_id}/watchlist",
        Router::new()
            .route("/tracking", get(tracking))
            .route("/sync", get(sync_status))
            .route("/entries/{id}/episodes", post(add_episode))
            .route("/entries/{id}/resolve", post(resolve)),
    )
}

#[derive(Serialize, sqlx::FromRow)]
struct Tracking {
    entry_id: String,
    episodes: sqlx::types::Json<Vec<Episode>>,
    conflict: Option<String>,
    conflict_id: Option<String>,
}

const TRACKING: &str = "SELECT e.id AS entry_id, p.conflict, p.conflict_id,
    (SELECT json_group_array(json_object('season', season, 'episode', episode))
     FROM (SELECT season, episode FROM watchlist_episodes
           WHERE entry_id=e.id ORDER BY season, episode)) AS episodes
    FROM watchlist_entries e
    LEFT JOIN trakt_connections c ON c.owner_id=e.owner_id AND c.state<>'disconnected'
    LEFT JOIN trakt_points p ON p.owner_id=c.owner_id AND p.account=c.account
        AND p.entry_id=e.id AND p.resolution IS NULL
    WHERE e.owner_id=?";

async fn tracking(
    State(state): State<AppState>,
    Path(owner): Path<String>,
) -> Result<Json<Vec<Tracking>>> {
    require_owner(&state.db, &owner).await?;
    Ok(Json(
        sqlx::query_as(&format!("{TRACKING} ORDER BY e.id"))
            .bind(owner)
            .fetch_all(&state.db)
            .await?,
    ))
}

#[derive(Serialize, sqlx::FromRow)]
struct SyncStatus {
    state: String,
    last_success: Option<String>,
}

async fn sync_status(
    State(state): State<AppState>,
    Path(owner): Path<String>,
) -> Result<Json<SyncStatus>> {
    require_owner(&state.db, &owner).await?;
    Ok(Json(
        sqlx::query_as("SELECT state,last_success FROM trakt_connections WHERE owner_id=?")
            .bind(owner)
            .fetch_optional(&state.db)
            .await?
            .unwrap_or(SyncStatus {
                state: "disconnected".into(),
                last_success: None,
            }),
    ))
}

async fn wake(tx: &mut SqliteConnection, owner: &str) -> Result<()> {
    sqlx::query(
        "UPDATE trakt_connections SET next_at=0
         WHERE owner_id=? AND attempts=0 AND state IN ('connected','conflict')",
    )
    .bind(owner)
    .execute(tx)
    .await?;
    Ok(())
}

async fn add_episode(
    State(state): State<AppState>,
    Path((owner, id)): Path<(String, String)>,
    Extension(provider): Extension<Option<TmdbService>>,
    Json(episode): Json<Episode>,
) -> Result<Json<Tracking>> {
    if !(0..=65535).contains(&episode.season) || !(1..=65535).contains(&episode.episode) {
        return Err(AppError::Validation(
            "Use season 0–65535 and episode 1–65535".into(),
        ));
    }
    let (kind, tmdb, recorded): (MediaKind, Option<i64>, bool) = sqlx::query_as(
        "SELECT kind,tmdb_id,EXISTS(SELECT 1 FROM watchlist_episodes
          WHERE entry_id=e.id AND season=? AND episode=?)
         FROM watchlist_entries e WHERE owner_id=? AND id=?",
    )
    .bind(episode.season)
    .bind(episode.episode)
    .bind(&owner)
    .bind(&id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Watchlist Entry not found".into()))?;
    if kind != MediaKind::Series {
        return Err(AppError::Validation("Only series have episodes".into()));
    }
    if !recorded
        && let (Some(provider), Some(series)) = (provider, tmdb)
        && !provider
            .episode_exists(series, episode.season, episode.episode)
            .await
            .map_err(|_| {
                AppError::ServiceUnavailable(
                    "Could not verify this episode with TMDB. Try again later.".into(),
                )
            })?
    {
        return Err(AppError::Validation(
            "TMDB has no such episode for this series. Check the season and episode.".into(),
        ));
    }
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let added = sqlx::query(
        "INSERT INTO watchlist_episodes(entry_id,season,episode)
         SELECT id,?,? FROM watchlist_entries WHERE id=? AND owner_id=? AND tmdb_id IS ?
         ON CONFLICT(entry_id,season,episode) DO NOTHING",
    )
    .bind(episode.season)
    .bind(episode.episode)
    .bind(&id)
    .bind(&owner)
    .bind(tmdb)
    .execute(&mut *tx)
    .await?;
    if added.rows_affected() > 0 {
        sqlx::query(
            "UPDATE watchlist_entries SET status='watching'
             WHERE owner_id=? AND id=? AND status='planned'",
        )
        .bind(&owner)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
        wake(&mut tx, &owner).await?;
    }
    let entry = sqlx::query_as(&format!("{TRACKING} AND e.id=? AND e.tmdb_id IS ?"))
        .bind(owner)
        .bind(id)
        .bind(tmdb)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            AppError::Conflict("This series changed. Refresh before logging an episode.".into())
        })?;
    tx.commit().await?;
    Ok(Json(entry))
}

#[derive(Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
enum Choice {
    Local,
    Remote,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resolution {
    choice: Choice,
    conflict_id: String,
}

async fn resolve(
    State(state): State<AppState>,
    Path((owner, id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(request): Json<Resolution>,
) -> Result<StatusCode> {
    vault::require(&state.db, &owner, &headers).await?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let resolved = sqlx::query(
        "UPDATE trakt_points SET resolution=? WHERE owner_id=? AND entry_id=?
         AND conflict_id=? AND conflict IS NOT NULL AND resolution IS NULL
         AND status=(SELECT e.status FROM watchlist_entries e
                     WHERE e.id=trakt_points.entry_id AND e.owner_id=trakt_points.owner_id)
         AND episode_count=(SELECT count(*) FROM watchlist_episodes w
                            WHERE w.entry_id=trakt_points.entry_id)
         AND account=(SELECT account FROM trakt_connections
                      WHERE owner_id=? AND state<>'disconnected')",
    )
    .bind(request.choice)
    .bind(&owner)
    .bind(id)
    .bind(request.conflict_id)
    .bind(&owner)
    .execute(&mut *tx)
    .await?;
    if resolved.rows_affected() == 0 {
        return Err(AppError::Conflict(
            "This conflict changed. Refresh the Watchlist before resolving it.".into(),
        ));
    }
    wake(&mut tx, &owner).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
