use std::{collections::HashMap, sync::Arc};

use axum::{
    Form, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, Redirect},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use url::Url;
use uuid::Uuid;

type Codes = Arc<Mutex<HashMap<String, String>>>;

pub(super) fn router() -> Router {
    Router::new()
        .route("/{provider}/oauth/authorize", get(consent).post(decide))
        .route("/{provider}/oauth/token", post(token))
        .with_state(Codes::default())
}

async fn consent(Path(provider): Path<String>) -> Result<Html<String>, StatusCode> {
    let label = match provider.as_str() {
        "anilist" => "AniList",
        "trakt" => "Trakt",
        _ => return Err(StatusCode::NOT_FOUND),
    };
    Ok(Html(format!(
        r#"<!doctype html><html lang="en"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="referrer" content="no-referrer"><title>Connect {label}</title>
<style>body{{font:1.1rem/1.5 system-ui;background:#f3f5f7;color:#213245;margin:0;padding:16px}}main{{max-width:24rem;margin:10vh auto;background:white;border-radius:20px;padding:2rem}}button{{padding:.7rem 1rem;border:none;border-radius:12px;background:#edf2f7;font:inherit;cursor:pointer}}button:first-child{{background:#22476a;color:white}}</style>
<main><small>OpenHome · Simulated authorization</small><h1>Connect {label}?</h1>
<p>Allow OpenHome to read your lists and update progress on this test account.</p>
<form method="post"><button name="decision" value="approve">Approve</button> <button name="decision" value="deny">Cancel</button></form></main></html>"#
    )))
}

#[derive(Deserialize)]
struct Authorization {
    redirect_uri: String,
    client_id: String,
    state: String,
}

async fn decide(
    State(codes): State<Codes>,
    Path(provider): Path<String>,
    Query(query): Query<Authorization>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Redirect, StatusCode> {
    let origin = std::env::var_os("INTEGRATIONS_OAUTH_FILE")
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
        .and_then(|config| config["origin"].as_str().map(str::to_owned))
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    if !matches!(provider.as_str(), "anilist" | "trakt")
        || query.client_id != "fixture-client"
        || query.redirect_uri
            != format!(
                "{}/settings/integrations/callback/{provider}",
                origin.trim_end_matches('/')
            )
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut callback = Url::parse(&query.redirect_uri).map_err(|_| StatusCode::BAD_REQUEST)?;
    callback
        .query_pairs_mut()
        .append_pair("state", &query.state);
    if form.get("decision").is_some_and(|value| value == "approve") {
        let code = Uuid::new_v4().to_string();
        codes.lock().await.insert(code.clone(), query.redirect_uri);
        callback.query_pairs_mut().append_pair("code", &code);
    } else {
        callback
            .query_pairs_mut()
            .append_pair("error", "access_denied");
    }
    Ok(Redirect::to(callback.as_str()))
}

async fn token(
    State(codes): State<Codes>,
    Path(provider): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    if body["client_id"] != "fixture-client" || body["client_secret"] != "fixture-secret" {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let refresh = match body["grant_type"].as_str() {
        Some("authorization_code") => {
            let code = body["code"].as_str().ok_or(StatusCode::BAD_REQUEST)?;
            let redirect = codes
                .lock()
                .await
                .remove(code)
                .ok_or(StatusCode::UNAUTHORIZED)?;
            if body["redirect_uri"] != redirect || !redirect.ends_with(&format!("/{provider}")) {
                return Err(StatusCode::UNAUTHORIZED);
            }
            false
        }
        Some("refresh_token")
            if provider == "trakt" && body["refresh_token"] == "preview-refresh" =>
        {
            true
        }
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let mut result = json!({"access_token":format!("fixture-{provider}"),"token_type":"Bearer","expires_in":3600,"created_at":chrono::Utc::now().timestamp()});
    if provider == "trakt" {
        result["refresh_token"] = json!("preview-refresh");
        if !refresh {
            result["expires_in"] = json!(90);
        }
    }
    Ok(Json(result))
}
