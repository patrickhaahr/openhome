pub mod oauth;
mod status;
pub mod vault;

#[cfg(test)]
mod tests;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, header},
    middleware,
    response::Response,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::sync::Mutex;

use super::{
    reading::{providers::Providers, sync},
    trakt,
};
use crate::{
    AppState,
    error::{AppError, Result},
};
use vault::Credential;

static MANAGEMENT: Mutex<()> = Mutex::const_new(());

pub(crate) async fn management(
    db: &SqlitePool,
    owner: &str,
    headers: &HeaderMap,
) -> Result<tokio::sync::MutexGuard<'static, ()>> {
    vault::require(db, owner, headers).await?;
    let guard = MANAGEMENT.lock().await;
    vault::require(db, owner, headers).await?;
    Ok(guard)
}

const PROVIDERS: [&str; 4] = ["anilist", "hardcover", "metron", "trakt"];

pub fn router(providers: Providers) -> Router<AppState> {
    Router::new()
        .nest(
            "/api/household-users/{owner_id}/integrations",
            Router::new()
                .route("/", get(status::list))
                .route("/verify", post(verify))
                .route("/lock", post(lock))
                .route("/{provider}/{action}", post(manage)),
        )
        .layer(Extension(providers))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(middleware::map_response(
            |mut response: Response| async move {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                response
            },
        ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verification {
    code: String,
}

fn invalid() -> AppError {
    AppError::Validation("Invalid integration request".into())
}

async fn verify(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    body: std::result::Result<Json<Verification>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(input) = body.map_err(|_| invalid())?;
    let session = vault::verify(&state.db, &owner, &input.code).await?;
    Ok(Json(json!({"session":session})))
}

async fn lock(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>> {
    let _guard = management(&state.db, &owner, &headers).await?;
    vault::lock(&state.db, &owner, &headers).await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Input {
    Token { token: String },
    OAuth { code: String, state: String },
    Empty {},
}

async fn manage(
    State(state): State<AppState>,
    Path((owner, provider, action)): Path<(String, String, String)>,
    Extension(providers): Extension<Providers>,
    headers: HeaderMap,
    body: std::result::Result<Json<Input>, JsonRejection>,
) -> Result<Json<Value>> {
    let db = &state.db;
    let _guard = management(db, &owner, &headers).await?;
    let Json(input) = body.map_err(|_| invalid())?;
    let provider = provider.as_str();
    if !PROVIDERS.contains(&provider) {
        return Err(invalid());
    }
    let connection = Connection {
        db,
        owner: &owner,
        provider,
        providers: &providers,
    };
    if let ("disconnect", Input::Empty {}) = (action.as_str(), &input) {
        connection.clear().await?;
        return Ok(Json(json!({})));
    }
    if provider == "anilist" && !providers.approved() {
        return Err(AppError::ServiceUnavailable(
            "AniList tracker permission is required".into(),
        ));
    }
    match (provider, action.as_str(), input) {
        ("anilist" | "trakt", "start", Input::Empty {}) => {
            let url = oauth::start(db, &owner, provider, &headers, &providers).await?;
            return Ok(Json(json!({"url":url})));
        }
        ("anilist" | "trakt", "callback", Input::OAuth { code, state }) => {
            let credential =
                oauth::callback(db, &owner, provider, &headers, &providers, &code, &state).await?;
            connection.replace(Some(&credential)).await?;
        }
        ("hardcover" | "metron", "connect", Input::Token { token }) => {
            let token = token.trim();
            let token = token.strip_prefix("Bearer ").unwrap_or(token).trim();
            if token.is_empty()
                || token.len() > 16384
                || !token.bytes().all(|c| c.is_ascii_graphic())
            {
                return Err(invalid());
            }
            connection
                .replace(Some(&Credential {
                    token: token.to_owned(),
                    username: None,
                    refresh: None,
                    expires_at: None,
                }))
                .await?;
        }
        (_, "enable", Input::Empty {}) if providers.has_server_token(&owner, provider) => {
            connection.replace(None).await?;
        }
        (_, "test", Input::Empty {}) => {
            let resolved = providers.resolved(db, &owner).await;
            connection.check(&resolved).await?;
        }
        ("trakt" | "hardcover" | "anilist", "sync", Input::Empty {}) => {
            let resolved = providers.resolved(db, &owner).await;
            connection.change(&resolved, "sync").await?;
        }
        _ => return Err(invalid()),
    }
    Ok(Json(json!({})))
}

pub(crate) async fn clear_reading(
    db: &SqlitePool,
    owner: &str,
    provider: &str,
    providers: &Providers,
) -> Result<()> {
    Connection {
        db,
        owner,
        provider,
        providers,
    }
    .clear()
    .await
}

enum Account {
    Trakt(String),
    Reading(i64),
    Metron,
}

struct Connection<'a> {
    db: &'a SqlitePool,
    owner: &'a str,
    provider: &'a str,
    providers: &'a Providers,
}

impl Connection<'_> {
    async fn change(&self, providers: &Providers, action: &str) -> Result<()> {
        match self.provider {
            "trakt" => trakt::manage(self.db, self.owner, providers, action).await,
            "metron" => Ok(()),
            _ => sync::manage(self.db, self.owner, self.provider, providers, action).await,
        }
    }

    async fn check(&self, providers: &Providers) -> Result<()> {
        let outcome = match self.provider {
            "trakt" => self.change(providers, "test").await,
            _ => providers
                .check_candidate(self.db, self.owner, self.provider)
                .await
                .map(|_| ()),
        };
        self.record(outcome.is_ok()).await?;
        outcome.map_err(|_| {
            AppError::ServiceUnavailable(
                "Connection test failed. Check your credentials and retry.".into(),
            )
        })
    }

    async fn clear(&self) -> Result<()> {
        oauth::invalidate(self.db, self.owner, self.provider).await?;
        self.change(self.providers, "disconnect").await?;
        let _guard = oauth::REFRESH.lock().await;
        vault::remove(self.db, self.owner, self.provider).await?;
        sqlx::query("DELETE FROM integration_checks WHERE owner_id=? AND provider=?")
            .bind(self.owner)
            .bind(self.provider)
            .execute(self.db)
            .await?;
        Ok(())
    }

    async fn inspect(&self, credential: Option<&Credential>) -> Result<Account> {
        if credential.is_some() && !vault::ready(self.owner) {
            return Err(AppError::ServiceUnavailable(
                "Integration credentials are unavailable".into(),
            ));
        }
        if self.provider == "trakt" {
            let value = credential.ok_or_else(invalid)?;
            return trakt::check_candidate(
                self.db,
                self.owner,
                self.providers,
                value.token.clone(),
                oauth::trakt_client_id(self.providers)?,
            )
            .await
            .map(Account::Trakt);
        }
        let candidate = match credential {
            Some(value) => self
                .providers
                .with_credential(self.owner, self.provider, value),
            None => self.providers.clone(),
        };
        Ok(
            match candidate
                .check_candidate(self.db, self.owner, self.provider)
                .await?
            {
                Some(id) => Account::Reading(id),
                None => Account::Metron,
            },
        )
    }

    async fn replace(&self, credential: Option<&Credential>) -> Result<()> {
        let account = match self.inspect(credential).await {
            Ok(account) => account,
            Err(error) => {
                self.record(false).await?;
                return Err(error);
            }
        };
        oauth::invalidate(self.db, self.owner, self.provider).await?;
        self.change(self.providers, "disconnect").await?;
        {
            let _guard = oauth::REFRESH.lock().await;
            match credential {
                Some(value) => vault::save(self.db, self.owner, self.provider, value).await?,
                None => vault::remove(self.db, self.owner, self.provider).await?,
            }
        }
        let outcome = match account {
            Account::Reading(id) => sync::activate(self.db, self.owner, self.provider, id).await,
            Account::Trakt(id) => trakt::activate(self.db, self.owner, &id).await,
            Account::Metron => Ok(()),
        };
        self.record(outcome.is_ok()).await?;
        outcome
    }

    async fn record(&self, success: bool) -> Result<()> {
        sqlx::query("INSERT INTO integration_checks(owner_id, provider, last_success, failed_at)
                     VALUES (?1, ?2, iif(?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),NULL),
                             iif(?3,NULL,strftime('%Y-%m-%dT%H:%M:%fZ','now')))
                     ON CONFLICT(owner_id, provider) DO UPDATE SET
                     last_success=coalesce(excluded.last_success,last_success), failed_at=excluded.failed_at")
            .bind(self.owner).bind(self.provider).bind(success).execute(self.db).await?;
        Ok(())
    }
}
