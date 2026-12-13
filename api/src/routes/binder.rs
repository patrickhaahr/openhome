use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};

use crate::{
    AppState,
    error::{AppError, destination_required, error_response},
    routes::creation_response,
    services::{
        binder::{
            self, AddEntry, Addition, BinderEntry, BinderError, EditEntry, Entries, EntriesFilter,
        },
        optcg::Optcg,
    },
};

pub fn router(catalogue: Optcg) -> Router<AppState> {
    Router::new()
        .route("/api/binder/entries", get(entries).post(add_entry))
        .route(
            "/api/household-users/{owner_id}/binder/entries/{id}",
            get(entry).patch(edit_entry).delete(remove_entry),
        )
        .layer(Extension(catalogue))
}

async fn entry(
    State(state): State<AppState>,
    Path((owner_id, id)): Path<(String, String)>,
) -> Result<Json<BinderEntry>, BinderError> {
    Ok(Json(binder::entry(&state.db, &owner_id, &id).await?))
}

async fn edit_entry(
    State(state): State<AppState>,
    Path((owner_id, id)): Path<(String, String)>,
    Json(request): Json<EditEntry>,
) -> Result<Json<BinderEntry>, BinderError> {
    Ok(Json(
        binder::edit_entry(&state.db, &owner_id, &id, request).await?,
    ))
}

async fn remove_entry(
    State(state): State<AppState>,
    Path((owner_id, id)): Path<(String, String)>,
) -> Result<StatusCode, BinderError> {
    binder::remove_entry(&state.db, &owner_id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn entries(
    State(state): State<AppState>,
    Query(filter): Query<EntriesFilter>,
) -> Result<Json<Entries>, BinderError> {
    Ok(Json(binder::entries(&state.db, filter).await?))
}

async fn add_entry(
    State(state): State<AppState>,
    Extension(catalogue): Extension<Optcg>,
    Json(request): Json<AddEntry>,
) -> Result<(StatusCode, Json<Addition>), BinderError> {
    let addition = binder::add_entry(&state.db, &catalogue, request).await?;
    Ok(creation_response(addition.replayed, addition))
}

impl IntoResponse for BinderError {
    fn into_response(self) -> Response {
        match self {
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::NotFound(message) => AppError::NotFound(message).into_response(),
            Self::Conflict(message) => AppError::Conflict(message).into_response(),
            Self::DestinationRequired { choices } => destination_required(
                "binder_destination_required",
                "Choose a Household User before adding a Binder Entry",
                "Which household owner's Binder should receive this card?",
                choices,
            ),
            Self::NotListed => error_response(
                StatusCode::NOT_FOUND,
                Some("card_not_listed"),
                "The catalogue does not list this card; search_cards its Card Code to see its variants",
            ),
            Self::Cards(error) => error.into_response(),
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}
