use super::stubs::serve;
use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

enum Protection {
    Enabled,
    Disabled,
    Paused(Instant),
}
type Guard = Arc<Mutex<Protection>>;
#[derive(Deserialize)]
struct Change {
    enabled: bool,
    duration: Option<u64>,
}

async fn status(State(state): State<Guard>) -> Json<Value> {
    let (enabled, remaining) = match *state.lock().await {
        Protection::Enabled => (true, 0),
        Protection::Disabled => (false, 0),
        Protection::Paused(until) => {
            let ms = until.saturating_duration_since(Instant::now()).as_millis() as u64;
            (ms == 0, ms)
        }
    };
    Json(
        json!({"running":true,"version":"synthetic","protection_enabled":enabled,"protection_disabled_duration":remaining}),
    )
}
async fn change(State(state): State<Guard>, Json(change): Json<Change>) {
    *state.lock().await = match (change.enabled, change.duration) {
        (true, _) => Protection::Enabled,
        (false, None) => Protection::Disabled,
        (false, Some(ms)) => Protection::Paused(Instant::now() + Duration::from_millis(ms)),
    };
}
pub async fn adguard() -> anyhow::Result<String> {
    serve(
        Router::new()
            .route("/control/status", get(status))
            .route("/control/protection", post(change))
            .with_state(Arc::new(Mutex::new(Protection::Enabled))),
    )
    .await
}
pub async fn lichess() -> anyhow::Result<String> {
    serve(Router::new().route("/daily",get(||async{Json(json!({"game":{"pgn":"f3 e5 g4"},"puzzle":{"id":"daily","rating":900,"themes":["mateIn1"],"solution":["d8h4"]}}))}))
    .route("/next",get(||async{Json(json!({"game":{"pgn":"e4 e5 Bc4 Nc6"},"puzzle":{"id":"extra","rating":1000,"themes":["mateIn2"],"solution":["d1h5","g8f6","h5f7"]}}))}))).await
}
