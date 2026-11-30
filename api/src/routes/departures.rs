use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use serde::Deserialize;

use crate::services::departures::{
    DeparturesRead, DeparturesService, DeparturesUnavailable, StopId,
};

#[derive(Deserialize)]
struct Params {
    stop: Option<StopId>,
}

pub fn router(service: Option<DeparturesService>) -> Router<crate::AppState> {
    Router::new()
        .route("/api/departures", get(read))
        .with_state(service)
}

async fn read(
    State(service): State<Option<DeparturesService>>,
    Query(params): Query<Params>,
) -> Json<DeparturesRead> {
    Json(match service {
        Some(service) => service.read(params.stop).await,
        None => DeparturesRead::Unavailable {
            reason: DeparturesUnavailable::MissingConfiguration,
        },
    })
}
