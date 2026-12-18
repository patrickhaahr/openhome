use axum::{
    Extension, Json,
    extract::{Path, State},
    http::HeaderMap,
};
use chrono::Utc;
use serde::Serialize;

use super::{Connection, PROVIDERS, Providers, oauth, vault};
use crate::{AppState, error::Result};

#[derive(Serialize)]
pub(super) struct Status {
    provider: &'static str,
    state: String,
    last_success: Option<String>,
    linked: bool,
    #[serde(flatten)]
    setup: Setup,
    expires_at: Option<i64>,
    error: Option<&'static str>,
}

#[derive(Serialize)]
struct Setup {
    configured: bool,
    server_credentials: bool,
    oauth: bool,
}

pub(super) async fn list(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Extension(providers): Extension<Providers>,
    headers: HeaderMap,
) -> Result<Json<Vec<Status>>> {
    vault::require(&state.db, &owner, &headers).await?;
    let ready = vault::ready(&owner);
    let mut statuses = Vec::new();
    for provider in PROVIDERS {
        let connection = Connection {
            db: &state.db,
            owner: &owner,
            provider,
            providers: &providers,
        };
        statuses.push(connection.status(provider, ready).await?);
    }
    Ok(Json(statuses))
}

#[derive(sqlx::FromRow)]
struct Activity {
    state: Option<String>,
    synced: Option<String>,
    tested: Option<String>,
    trakt_error: Option<String>,
    failed: Option<String>,
}

impl Connection<'_> {
    async fn activity(&self) -> Result<Activity> {
        Ok(sqlx::query_as(
            "SELECT CASE WHEN r.state = 'connected' AND EXISTS (
                          SELECT 1 FROM reading_conflicts WHERE owner_id=?1 AND provider=?2)
                        THEN 'conflict' ELSE coalesce(r.state,t.state) END AS state,
                    coalesce(r.last_synced_at,t.last_success) AS synced,
                    c.last_success AS tested, c.failed_at AS failed, t.error AS trakt_error
               FROM (SELECT ?1 AS owner_id, ?2 AS provider) s
               LEFT JOIN integration_checks c USING(owner_id, provider)
               LEFT JOIN reading_connections r USING(owner_id, provider)
               LEFT JOIN trakt_connections t ON s.provider='trakt' AND t.owner_id=s.owner_id
                   AND t.state <> 'disconnected'",
        )
        .bind(self.owner)
        .bind(self.provider)
        .fetch_one(self.db)
        .await?)
    }

    async fn status(&self, provider: &'static str, ready: bool) -> Result<Status> {
        let activity = self.activity().await?;
        let denied = provider == "anilist" && !self.providers.approved();
        let server_credentials = !denied && self.providers.has_server_token(self.owner, provider);
        let oauth = ready
            && matches!(provider, "anilist" | "trakt")
            && oauth::configured(provider, self.providers);
        let configured =
            server_credentials || oauth || (ready && matches!(provider, "hardcover" | "metron"));
        let saved = vault::load(self.db, self.owner, provider).await;
        let unavailable = saved.is_err();
        let credential = saved.ok().flatten();
        let expires_at = credential.as_ref().and_then(|value| value.expires_at);
        let expired =
            provider != "trakt" && expires_at.is_some_and(|end| end <= Utc::now().timestamp());
        let state = match activity.state.as_deref() {
            _ if denied => "permission_required",
            _ if unavailable
                || expired
                || activity.state.is_some() && credential.is_none() && !server_credentials =>
            {
                "reauthorize"
            }
            Some(value) => value,
            None if provider == "metron"
                && (credential.is_some() || server_credentials && activity.tested.is_some()) =>
            {
                "connected"
            }
            None if !configured => "unconfigured",
            None => "disconnected",
        };
        let last_success = activity.synced.max(activity.tested);
        let error = match state {
            "permission_required" => Some("AniList tracker approval is required."),
            "reauthorize" => Some("Reconnect this account to resume."),
            "retrying" => Some(match activity.trakt_error.as_deref() {
                Some("plan_limit") => {
                    "Trakt watchlist full. Watched history still syncs. Plan additions retry hourly."
                }
                Some("invalid_snapshot") => {
                    "Trakt returned incomplete or invalid data. OpenHome will retry automatically."
                }
                _ => "Sync failed. OpenHome will retry automatically.",
            }),
            "conflict" => Some("Resolve the conflicting changes in your list."),
            _ if activity.failed.is_some() && activity.failed >= last_success => {
                Some("Connection test failed. Check your credentials and retry.")
            }
            _ => None,
        };
        Ok(Status {
            provider,
            state: state.to_owned(),
            last_success,
            linked: unavailable
                || credential.is_some()
                || activity.state.is_some()
                || state == "connected",
            setup: Setup {
                configured,
                server_credentials,
                oauth,
            },
            expires_at,
            error,
        })
    }
}
