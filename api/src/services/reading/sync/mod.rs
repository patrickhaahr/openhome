mod reconcile;
mod worker;

#[cfg(test)]
mod tests;

use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::Mutex;
use uuid::Uuid;

use super::{
    providers::{Failure, Providers},
    require_owner,
};
use crate::{
    AppState,
    error::{AppError, Result},
    services::integrations::{clear_reading, management, oauth},
};

pub use worker::start;

static DELIVERY: Mutex<()> = Mutex::const_new(());
const SERVICES: [&str; 2] = ["anilist", "hardcover"];

pub fn router(providers: Providers) -> Router<AppState> {
    Router::new()
        .nest(
            "/api/household-users/{owner_id}/reading/connections",
            Router::new()
                .route("/", get(connections))
                .route("/{provider}", put(enable).delete(disconnect))
                .route("/{provider}/resolve", post(resolve)),
        )
        .layer(Extension(providers))
}

const CONFLICTS: &str = "SELECT c.*, p.conflict_edition_id AS remote_edition_id,
    e.catalog_edition_id IS NOT NULL AND e.catalog_edition_id IS NOT p.conflict_edition_id AS edition_mismatch
    FROM reading_conflicts c JOIN reading_entries e ON e.id=c.entry_id
    JOIN reading_sync_points p ON p.entry_id=c.entry_id
    WHERE c.owner_id=? AND c.provider=?";

#[derive(Serialize, sqlx::FromRow)]
struct Conflict {
    entry_id: String,
    conflict_id: String,
    status: String,
    progress: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    edition_mismatch: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    remote_edition_id: Option<String>,
    #[serde(skip)]
    total: Option<i64>,
}

#[derive(Serialize)]
struct Connection {
    provider: &'static str,
    state: String,
    conflicts: Vec<Conflict>,
    last_synced_at: Option<String>,
}

async fn connections(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Extension(providers): Extension<Providers>,
) -> Result<Json<Vec<Connection>>> {
    require_owner(&state.db, &owner).await?;
    let providers = providers.resolved(&state.db, &owner).await;
    let mut connections = Vec::new();
    for provider in SERVICES {
        let row: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT state, last_synced_at FROM reading_connections
             WHERE owner_id = ? AND provider = ?",
        )
        .bind(&owner)
        .bind(provider)
        .fetch_optional(&state.db)
        .await?;
        let conflicts = sqlx::query_as(&format!("{CONFLICTS} ORDER BY c.entry_id"))
            .bind(&owner)
            .bind(provider)
            .fetch_all(&state.db)
            .await?;
        let (phase, last_synced_at) = row.unzip();
        let phase = match (phase, providers.configured(&owner, provider)) {
            (None, Err(Failure::Permission)) => "permission_required".into(),
            (None, Err(_)) => "unconfigured".into(),
            (None, Ok(())) => "available".into(),
            (Some(_), Err(_)) => "reauthorize".into(),
            (Some(s), _) if s == "connected" && !conflicts.is_empty() => "conflict".into(),
            (Some(s), _) => s,
        };
        connections.push(Connection {
            provider,
            state: phase,
            conflicts,
            last_synced_at: last_synced_at.flatten(),
        });
    }
    connections.push(Connection {
        provider: "metron",
        state: if providers.configured(&owner, "metron").is_ok() {
            "available"
        } else {
            "unconfigured"
        }
        .into(),
        conflicts: vec![],
        last_synced_at: None,
    });
    Ok(Json(connections))
}

async fn validate(db: &SqlitePool, owner: &str, provider: &str) -> Result<()> {
    if !SERVICES.contains(&provider) {
        return Err(AppError::Validation("This service cannot sync".into()));
    }
    require_owner(db, owner).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Consent {}

async fn enable(
    State(state): State<AppState>,
    Path((owner, provider)): Path<(String, String)>,
    Extension(providers): Extension<Providers>,
    headers: HeaderMap,
    Json(_): Json<Consent>,
) -> Result<StatusCode> {
    let _management = management(&state.db, &owner, &headers).await?;
    let providers = providers.resolved(&state.db, &owner).await;
    manage(&state.db, &owner, &provider, &providers, "enable").await?;
    oauth::invalidate(&state.db, &owner, &provider).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn disconnect(
    State(state): State<AppState>,
    Path((owner, provider)): Path<(String, String)>,
    Extension(providers): Extension<Providers>,
    headers: HeaderMap,
) -> Result<StatusCode> {
    let _management = management(&state.db, &owner, &headers).await?;
    validate(&state.db, &owner, &provider).await?;
    clear_reading(&state.db, &owner, &provider, &providers).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn activate(db: &SqlitePool, owner: &str, provider: &str, account: i64) -> Result<()> {
    validate(db, owner, provider).await?;
    enroll(db, owner, provider, Some(account)).await
}

async fn enroll(db: &SqlitePool, owner: &str, provider: &str, account: Option<i64>) -> Result<()> {
    let result = sqlx::query(
        "INSERT INTO reading_connections (owner_id, provider, generation, account) VALUES (?, ?, ?, ?)
         ON CONFLICT(owner_id, provider) DO UPDATE SET
         generation = excluded.generation, state = 'connected', next_at = 0, failures = 0,
         account=coalesce(excluded.account, reading_connections.account)
         WHERE state = 'reauthorize'",
    )
    .bind(owner)
    .bind(provider)
    .bind(Uuid::new_v4().to_string())
    .bind(account.map(|id|id.to_string()))
    .execute(db)
    .await;
    match result {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => Err(
            AppError::Conflict("Another member is already using this account".into()),
        ),
        Err(error) => Err(error.into()),
        Ok(_) => Ok(()),
    }
}

pub async fn manage(
    db: &SqlitePool,
    owner: &str,
    provider: &str,
    providers: &Providers,
    action: &str,
) -> Result<()> {
    validate(db, owner, provider).await?;
    if action == "disconnect" {
        let _delivery = DELIVERY.lock().await;
        sqlx::query("DELETE FROM reading_connections WHERE owner_id = ? AND provider = ?")
            .bind(owner)
            .bind(provider)
            .execute(db)
            .await?;
        return Ok(());
    }
    providers.configured(owner, provider).map_err(|error| {
        AppError::ServiceUnavailable(match error {
            Failure::Permission => "AniList tracker permission is required".into(),
            _ => "Configure an authorized account for this Household User first".into(),
        })
    })?;
    match action {
        "enable" => enroll(db, owner, provider, None).await?,
        "sync" => {
            let result = sqlx::query(
                "UPDATE reading_connections SET next_at=0
                 WHERE owner_id=? AND provider=? AND state <> 'reauthorize'",
            )
            .bind(owner)
            .bind(provider)
            .execute(db)
            .await?;
            if result.rows_affected() == 0 {
                return Err(AppError::Conflict(
                    "Reconnect this account before syncing".into(),
                ));
            }
        }
        _ => {
            return Err(AppError::Validation(
                "Unknown reading connection action".into(),
            ));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Choice {
    Remote,
    Local,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resolution {
    entry_id: String,
    conflict_id: String,
    choice: Choice,
}

async fn resolve(
    State(state): State<AppState>,
    Path((owner, provider)): Path<(String, String)>,
    headers: HeaderMap,
    Json(input): Json<Resolution>,
) -> Result<StatusCode> {
    let _management = management(&state.db, &owner, &headers).await?;
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let conflict: Conflict = sqlx::query_as(&format!(
        "{CONFLICTS} AND c.entry_id = ? AND c.conflict_id = ?"
    ))
    .bind(&owner)
    .bind(&provider)
    .bind(&input.entry_id)
    .bind(input.conflict_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::Conflict("This conflict changed. Refresh and try again".into()))?;
    if conflict.edition_mismatch {
        return Err(AppError::Conflict(
            "Choose the matching Hardcover edition before resolving progress".into(),
        ));
    }
    if matches!(input.choice, Choice::Remote) {
        reconcile::apply(
            &mut tx,
            &input.entry_id,
            &conflict.status,
            conflict.progress,
            conflict.total,
        )
        .await?;
    }
    reconcile::acknowledge(
        &mut tx,
        &input.entry_id,
        &conflict.status,
        conflict.progress,
    )
    .await?;
    sqlx::query(
        "UPDATE reading_connections SET next_at = 0
         WHERE owner_id = ? AND provider = ? AND state = 'connected'",
    )
    .bind(owner)
    .bind(provider)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
