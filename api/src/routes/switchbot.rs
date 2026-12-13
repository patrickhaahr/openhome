use std::sync::Arc;

use axum::{Json, Router, extract::State, routing::post};

use crate::error::{AppError, Result};
use crate::services::{
    bridge::Message,
    switchbot::{LightCommand, SwitchbotService},
};

pub fn router(service: Option<SwitchbotService>) -> Router {
    Router::new()
        .route(
            "/api/lights/on",
            post(|state| send_command(state, LightCommand::On)),
        )
        .route(
            "/api/lights/off",
            post(|state| send_command(state, LightCommand::Off)),
        )
        .with_state(service.map(Arc::new))
}

async fn send_command(
    State(service): State<Option<Arc<SwitchbotService>>>,
    command: LightCommand,
) -> Result<Json<Message>> {
    let service = service.ok_or_else(|| {
        AppError::ServiceUnavailable("SwitchBot service is not configured".into())
    })?;
    Ok(Json(service.send_light_command(command).await?))
}
