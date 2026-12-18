mod episodes;
mod merge;
mod reconcile;
#[cfg(test)]
mod tests;
mod transport;
mod worker;

pub use episodes::router;
pub use worker::start;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::Mutex;
use uuid::Uuid;

use super::{
    integrations::oauth,
    reading::providers::Providers,
    watchlist::{MediaKind, WatchStatus},
};
use crate::error::AppError;
use transport::Client;

static DELIVERY: Mutex<()> = Mutex::const_new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    Auth,
    Retry(u64),
    Limit,
    Invalid,
    Uncertain,
}

#[derive(Debug, Clone)]
struct Remote {
    kind: MediaKind,
    tmdb: i64,
    title: String,
    planned: bool,
    completed: bool,
    episodes: Vec<Episode>,
    watched_at: Option<String>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::FromRow,
)]
#[serde(deny_unknown_fields)]
struct Episode {
    season: i64,
    episode: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Action {
    Plan,
    Unplan,
    Movie,
    Episode(Episode),
}

async fn client(db: &SqlitePool, owner: &str, providers: &Providers) -> Result<Client, Failure> {
    let (token, key) = oauth::trakt_token(db, owner, providers)
        .await
        .map_err(|error| {
            if matches!(error, AppError::ServiceUnavailable(_)) {
                Failure::Retry(0)
            } else {
                Failure::Auth
            }
        })?;
    Client::new(providers, token, key)
}

async fn limited(db: &SqlitePool, seconds: u64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO trakt_limit(id,retry_at) VALUES(1,unixepoch()+?)
        ON CONFLICT(id) DO UPDATE SET retry_at=max(retry_at,excluded.retry_at)",
    )
    .bind(i64::try_from(seconds).unwrap_or(i64::MAX / 2))
    .execute(db)
    .await?;
    Ok(())
}

pub async fn manage(
    db: &SqlitePool,
    owner: &str,
    providers: &Providers,
    action: &str,
) -> Result<(), AppError> {
    let _guard = DELIVERY.lock().await;
    let generation = Uuid::new_v4().to_string();
    match action {
        "disconnect" => {
            sqlx::query(
                "UPDATE trakt_connections SET generation=?, state='disconnected', error=NULL
                WHERE owner_id=?",
            )
            .bind(generation)
            .bind(owner)
            .execute(db)
            .await?;
        }
        "sync" => {
            if sqlx::query(
                "UPDATE trakt_connections SET next_at=0,state='syncing'
                WHERE owner_id=? AND state NOT IN ('disconnected','reauthorize')",
            )
            .bind(owner)
            .execute(db)
            .await?
            .rows_affected()
                == 0
            {
                return Err(AppError::Conflict("Reconnect Trakt to sync".into()));
            }
        }
        "test" => {
            let account = verified_account(db, client(db, owner, providers).await).await?;

            let bound:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM trakt_connections WHERE owner_id=? AND account=? AND state<>'disconnected')")
                    .bind(owner).bind(&account).fetch_one(db).await?;
            if !bound {
                return Err(AppError::Conflict(
                    "Reconnect Trakt to verify this account".into(),
                ));
            }
        }
        _ => return Err(AppError::Validation("Unsupported Trakt action".into())),
    }
    Ok(())
}

pub async fn check_candidate(
    db: &SqlitePool,
    owner: &str,
    providers: &Providers,
    token: String,
    key: String,
) -> Result<String, AppError> {
    let _guard = DELIVERY.lock().await;
    let account = verified_account(db, Client::new(providers, token, key)).await?;
    if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM trakt_connections WHERE owner_id<>? AND account=? AND state<>'disconnected')")
        .bind(owner).bind(&account).fetch_one(db).await?{
        return Err(AppError::Conflict("Trakt account is already connected".into()));
    }
    Ok(account)
}

pub async fn activate(db: &SqlitePool, owner: &str, account: &str) -> Result<(), AppError> {
    let _guard = DELIVERY.lock().await;
    let generation = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO trakt_connections(owner_id,account,generation,state) VALUES(?,?,?,'syncing')
                ON CONFLICT(owner_id) DO UPDATE SET account=excluded.account,generation=excluded.generation,
                state='syncing',next_at=0,attempts=0,error=NULL,
                plan_retry_at=CASE WHEN account=excluded.account THEN plan_retry_at ELSE 0 END,
                last_success=CASE WHEN account=excluded.account THEN last_success END")
                .bind(owner).bind(account).bind(generation).execute(db).await.map_err(|error|{
                    if error.as_database_error().is_some_and(sqlx::error::DatabaseError::is_unique_violation){
                        AppError::Conflict("Trakt account is already connected".into())
                    } else { AppError::from(error) }
                })?;
    Ok(())
}

async fn verified_account(
    db: &SqlitePool,
    client: Result<Client, Failure>,
) -> Result<String, AppError> {
    let retry: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM trakt_limit WHERE retry_at>unixepoch())")
            .fetch_one(db)
            .await?;
    if retry {
        return Err(AppError::ServiceUnavailable("Trakt is rate limited".into()));
    }
    let check = async { client?.account().await }.await;
    let account = match check {
        Ok(id) => id,
        Err(error) => {
            if let Failure::Retry(seconds) = error {
                limited(db, seconds).await?;
            }
            return Err(AppError::ServiceUnavailable(
                "Could not verify Trakt account".into(),
            ));
        }
    };
    Ok(account)
}
