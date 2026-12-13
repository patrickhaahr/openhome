use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::services::adguard::{AdguardService, AdguardStatusResponse};

#[derive(Deserialize)]
struct PauseRequest {
    minutes: u64,
}

type Service = Option<Arc<AdguardService>>;
type Status = Result<Json<AdguardStatusResponse>>;

pub fn router(service: Option<AdguardService>) -> Router {
    Router::new()
        .route("/api/adguard/status", get(get_status))
        .route("/api/adguard/enable", post(enable_protection))
        .route("/api/adguard/disable", post(disable_protection))
        .route("/api/adguard/pause", post(pause_protection))
        .with_state(service.map(Arc::new))
}

fn configured(service: Service) -> Result<Arc<AdguardService>> {
    service.ok_or_else(|| AppError::ServiceUnavailable("AdGuard is not configured".into()))
}

async fn get_status(State(service): State<Service>) -> Status {
    Ok(Json(configured(service)?.get_status().await?))
}

async fn enable_protection(State(service): State<Service>) -> Status {
    Ok(Json(configured(service)?.set_protection(true, None).await?))
}

async fn disable_protection(State(service): State<Service>) -> Status {
    Ok(Json(
        configured(service)?.set_protection(false, None).await?,
    ))
}

async fn pause_protection(
    State(service): State<Service>,
    Json(payload): Json<PauseRequest>,
) -> Status {
    const MAX_MINUTES: u64 = 1440;
    if !(1..=MAX_MINUTES).contains(&payload.minutes) {
        return Err(AppError::Validation(format!(
            "minutes must be between 1 and {MAX_MINUTES}"
        )));
    }
    Ok(Json(
        configured(service)?
            .set_protection(false, Some(payload.minutes * 60_000))
            .await?,
    ))
}
