use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::services::{
    bridge::Message,
    ir::{IrRemote, IrService, IrStatusResponse},
};

#[derive(Deserialize)]
struct SendCommandRequest {
    command: Option<String>,
}

type Service = Option<Arc<IrService>>;

pub fn router(service: Option<IrService>) -> Router {
    Router::new()
        .route("/api/ir", get(get_status))
        .route(
            "/api/ir/edifier",
            post(|state, body| send_command(state, body, IrRemote::Edifier)),
        )
        .route(
            "/api/ir/lgtv",
            post(|state, body| send_command(state, body, IrRemote::LgTv)),
        )
        .with_state(service.map(Arc::new))
}

fn configured(service: Service) -> Result<Arc<IrService>> {
    service.ok_or_else(|| AppError::ServiceUnavailable("IR service is not configured".into()))
}

async fn get_status(State(service): State<Service>) -> Result<Json<IrStatusResponse>> {
    Ok(Json(configured(service)?.get_status().await?))
}

async fn send_command(
    State(service): State<Service>,
    Json(payload): Json<SendCommandRequest>,
    remote: IrRemote,
) -> Result<Json<Message>> {
    let command = payload
        .command
        .as_deref()
        .map(str::trim)
        .filter(|command| !command.is_empty())
        .ok_or_else(|| AppError::Validation("command is required".into()))?;
    Ok(Json(
        configured(service)?.send_command(remote, command).await?,
    ))
}
