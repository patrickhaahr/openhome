use std::time::Duration;

use axum::http::HeaderMap;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::sync::Mutex;
use url::Url;
use uuid::Uuid;

use super::vault::{self, Credential};
use crate::{
    error::{AppError, Result},
    services::{
        reading::providers::Providers,
        upstream::{USER_AGENT, bounded_body},
    },
};

#[cfg(test)]
mod tests;

pub static REFRESH: Mutex<()> = Mutex::const_new(());

#[derive(Deserialize)]
struct Applications {
    origin: String,
    anilist: Option<Client>,
    trakt: Option<Client>,
}

#[derive(Deserialize, Serialize)]
struct Client {
    client_id: String,
    client_secret: String,
}

struct Flow<'a> {
    provider: &'a str,
    client: Client,
    authorize: Url,
    token: String,
    redirect_uri: String,
}

fn unavailable() -> AppError {
    AppError::ServiceUnavailable("Provider sign-in is unavailable".into())
}

fn reauthorize() -> AppError {
    AppError::Unauthorized("Sign in to the provider again".into())
}

fn flow<'a>(provider: &'a str, providers: &Providers) -> Result<Flow<'a>> {
    let config: Applications = vault::config("INTEGRATIONS_OAUTH_FILE").ok_or_else(unavailable)?;
    config.flow(provider, providers).ok_or_else(unavailable)
}

impl Applications {
    fn flow<'a>(self, provider: &'a str, providers: &Providers) -> Option<Flow<'a>> {
        let origin = Url::parse(&self.origin).ok()?;
        let preview = providers.fixture_base();
        let loopback = preview.is_some()
            && origin.scheme() == "http"
            && matches!(origin.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if (origin.scheme() != "https" && !loopback)
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
            || !origin.username().is_empty()
            || origin.password().is_some()
        {
            return None;
        }
        let (client, web, api) = match provider {
            "anilist" if providers.approved() => (
                self.anilist?,
                "https://anilist.co/api/v2",
                "https://anilist.co/api/v2",
            ),
            "trakt" => (self.trakt?, "https://trakt.tv", "https://api.trakt.tv"),
            _ => return None,
        };
        if client.client_id.trim().is_empty() || client.client_secret.trim().is_empty() {
            return None;
        }
        let fixture = preview.map(|base| format!("{base}/{provider}"));
        let web = fixture.as_deref().unwrap_or(web);
        let api = fixture.as_deref().unwrap_or(api);
        Some(Flow {
            provider,
            client,
            authorize: Url::parse(&format!("{web}/oauth/authorize")).ok()?,
            token: format!("{api}/oauth/token"),
            redirect_uri: format!("{origin}settings/integrations/callback/{provider}"),
        })
    }
}

#[must_use]
pub fn configured(provider: &str, providers: &Providers) -> bool {
    flow(provider, providers).is_ok()
}

pub async fn start(
    db: &SqlitePool,
    owner: &str,
    provider: &str,
    headers: &HeaderMap,
    providers: &Providers,
) -> Result<String> {
    flow(provider, providers)?.begin(db, owner, headers).await
}

pub async fn invalidate(db: &SqlitePool, owner: &str, provider: &str) -> Result<()> {
    sqlx::query("DELETE FROM integration_oauth_states WHERE owner_id=? AND provider=?")
        .bind(owner)
        .bind(provider)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn callback(
    db: &SqlitePool,
    owner: &str,
    provider: &str,
    headers: &HeaderMap,
    providers: &Providers,
    code: &str,
    state: &str,
) -> Result<Credential> {
    let flow = flow(provider, providers)?;
    flow.consume(db, owner, headers, state).await?;
    if code.is_empty() || code.len() > 8192 {
        return Err(reauthorize());
    }
    flow.exchange(db, Grant::AuthorizationCode { code }).await
}

pub(super) fn trakt_client_id(providers: &Providers) -> Result<String> {
    Ok(flow("trakt", providers)?.client.client_id)
}

pub async fn trakt_token(
    db: &SqlitePool,
    owner: &str,
    providers: &Providers,
) -> Result<(String, String)> {
    let flow = flow("trakt", providers)?;
    let token = flow.access_token(db, owner).await?;
    Ok((token, flow.client.client_id))
}

#[derive(Serialize)]
#[serde(tag = "grant_type", rename_all = "snake_case")]
enum Grant<'a> {
    AuthorizationCode { code: &'a str },
    RefreshToken { refresh_token: &'a str },
}

#[derive(Serialize)]
struct Exchange<'a> {
    #[serde(flatten)]
    client: &'a Client,
    redirect_uri: &'a str,
    #[serde(flatten)]
    grant: Grant<'a>,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
    created_at: Option<i64>,
}

impl Flow<'_> {
    async fn access_token(&self, db: &SqlitePool, owner: &str) -> Result<String> {
        let _guard = REFRESH.lock().await;
        let mut credential = vault::load(db, owner, self.provider)
            .await?
            .ok_or_else(reauthorize)?;
        if credential
            .expires_at
            .is_none_or(|end| end <= Utc::now().timestamp() + 120)
        {
            let refresh_token = credential.refresh.as_deref().ok_or_else(reauthorize)?;
            credential = self
                .exchange(db, Grant::RefreshToken { refresh_token })
                .await?;
            vault::save(db, owner, self.provider, &credential).await?;
        }
        Ok(credential.token)
    }

    fn proof(&self, headers: &HeaderMap, state: &str) -> Result<Vec<u8>> {
        let session = headers.get("x-member-session").ok_or_else(reauthorize)?;
        let mut hash = Sha256::new();
        for field in [
            session.as_bytes(),
            state.as_bytes(),
            self.redirect_uri.as_bytes(),
            self.client.client_id.as_bytes(),
        ] {
            hash.update(field.len().to_be_bytes());
            hash.update(field);
        }
        Ok(hash.finalize().to_vec())
    }

    async fn begin(mut self, db: &SqlitePool, owner: &str, headers: &HeaderMap) -> Result<String> {
        let state = Uuid::new_v4().simple().to_string();
        sqlx::query(
            "INSERT INTO integration_oauth_states(owner_id,provider,proof,expires_at)
             VALUES(?,?,?,unixepoch()+600) ON CONFLICT(owner_id,provider) DO UPDATE SET
             proof=excluded.proof,expires_at=excluded.expires_at",
        )
        .bind(owner)
        .bind(self.provider)
        .bind(self.proof(headers, &state)?)
        .execute(db)
        .await?;
        self.authorize
            .query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.client.client_id)
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("state", &state);
        Ok(self.authorize.into())
    }

    async fn consume(
        &self,
        db: &SqlitePool,
        owner: &str,
        headers: &HeaderMap,
        state: &str,
    ) -> Result<()> {
        let consumed = sqlx::query(
            "DELETE FROM integration_oauth_states
             WHERE owner_id=? AND provider=? AND proof=? AND expires_at>unixepoch()",
        )
        .bind(owner)
        .bind(self.provider)
        .bind(self.proof(headers, state)?)
        .execute(db)
        .await?;
        if consumed.rows_affected() != 1 {
            return Err(AppError::Validation(
                "Sign-in request is invalid or expired".into(),
            ));
        }
        Ok(())
    }

    async fn exchange(&self, db: &SqlitePool, grant: Grant<'_>) -> Result<Credential> {
        let limited: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM integration_oauth_limits WHERE provider=? AND retry_at>unixepoch())",
        ).bind(self.provider).fetch_one(db).await?;
        if limited {
            return Err(unavailable());
        }
        let client = reqwest::Client::builder()
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()
            .map_err(|_| unavailable())?;
        let mut request = client
            .post(&self.token)
            .header("accept", "application/json");
        if self.provider == "trakt" {
            request = request
                .header("trakt-api-version", "2")
                .header("trakt-api-key", &self.client.client_id);
        }
        let response = request
            .json(&Exchange {
                client: &self.client,
                redirect_uri: &self.redirect_uri,
                grant,
            })
            .send()
            .await
            .map_err(|_| unavailable())?;
        match response.status().as_u16() {
            200 => (),
            400 | 401 | 403 => return Err(reauthorize()),
            429 => {
                let seconds = response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(60)
                    .max(1);
                sqlx::query(
                    "INSERT INTO integration_oauth_limits VALUES(?,unixepoch()+?)
                    ON CONFLICT(provider) DO UPDATE SET retry_at=max(retry_at,excluded.retry_at)",
                )
                .bind(self.provider)
                .bind(seconds)
                .execute(db)
                .await?;
                return Err(unavailable());
            }
            _ => return Err(unavailable()),
        }
        let bytes = bounded_body(response, 64 * 1024)
            .await
            .map_err(|_| unavailable())?;
        let token: Token = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
        let now = Utc::now().timestamp();
        let end = token
            .created_at
            .unwrap_or(now)
            .min(now)
            .checked_add(token.expires_in)
            .filter(|&expires| expires > now)
            .ok_or_else(reauthorize)?;
        if token.access_token.is_empty()
            || !token
                .access_token
                .bytes()
                .all(|byte| byte.is_ascii_graphic())
            || (self.provider == "trakt"
                && token.refresh_token.as_deref().is_none_or(str::is_empty))
        {
            return Err(reauthorize());
        }
        Ok(Credential {
            token: token.access_token,
            username: None,
            refresh: token.refresh_token,
            expires_at: Some(end),
        })
    }
}
