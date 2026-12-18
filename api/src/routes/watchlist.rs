use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;

use crate::{
    AppState,
    error::{AppError, destination_required, error_response},
    routes::creation_response,
    services::{
        imdb,
        tmdb::{MediaMetadata, TmdbService},
        watchlist::{
            self, AddEntry, Addition, EditEntry, EntriesFilter, MediaKind, WatchlistEntry,
            WatchlistError,
        },
    },
};

pub fn router(provider: Option<TmdbService>) -> Router<AppState> {
    Router::new()
        .route("/api/watchlist/search", get(search))
        .route(
            "/api/household-users/{owner_id}/watchlist/imdb",
            axum::routing::post(import_imdb),
        )
        .route(
            "/api/household-users/{owner_id}/watchlist/entries/{id}/metadata",
            axum::routing::post(enrich_entry),
        )
        .route("/api/watchlist/entries", get(entries).post(add_entry))
        .route(
            "/api/household-users/{owner_id}/watchlist/entries/{id}",
            get(entry).patch(edit_entry).delete(remove_entry),
        )
        .merge(crate::services::trakt::router())
        .layer(Extension(provider))
}

async fn import_imdb(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Extension(provider): Extension<Option<TmdbService>>,
    Json(request): Json<imdb::Import>,
) -> Result<Json<imdb::Report>, WatchlistError> {
    Ok(Json(
        imdb::import(&state.db, &owner, provider.as_ref(), request).await?,
    ))
}

async fn entries(
    State(state): State<AppState>,
    Query(filter): Query<EntriesFilter>,
) -> Result<Json<Vec<WatchlistEntry>>, WatchlistError> {
    Ok(Json(watchlist::entries(&state.db, filter).await?))
}

async fn add_entry(
    State(state): State<AppState>,
    Extension(provider): Extension<Option<TmdbService>>,
    Json(request): Json<AddEntry>,
) -> Result<(StatusCode, Json<Addition>), WatchlistError> {
    let addition = watchlist::add_entry(&state.db, request, provider.as_ref()).await?;
    Ok(creation_response(addition.replayed, addition))
}

async fn entry(
    State(state): State<AppState>,
    Path((owner_id, id)): Path<(String, String)>,
) -> Result<Json<WatchlistEntry>, WatchlistError> {
    Ok(Json(watchlist::entry(&state.db, &owner_id, &id).await?))
}

async fn edit_entry(
    State(state): State<AppState>,
    Path((owner_id, id)): Path<(String, String)>,
    Json(request): Json<EditEntry>,
) -> Result<Json<WatchlistEntry>, WatchlistError> {
    Ok(Json(
        watchlist::edit_entry(&state.db, &owner_id, &id, request).await?,
    ))
}

async fn remove_entry(
    State(state): State<AppState>,
    Path((owner_id, id)): Path<(String, String)>,
) -> Result<StatusCode, WatchlistError> {
    watchlist::remove_entry(&state.db, &owner_id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

impl IntoResponse for WatchlistError {
    fn into_response(self) -> Response {
        match self {
            Self::ProviderUnavailable => error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("tmdb_unavailable"),
                "TMDB is unavailable; you can still add a manual plan",
            ),
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::NotFound(message) => AppError::NotFound(message).into_response(),
            Self::Conflict(message) => AppError::Conflict(message).into_response(),
            Self::DestinationRequired { choices } => destination_required(
                "watchlist_destination_required",
                "Choose a Household User before adding a Watchlist Entry",
                "Which household owner's watchlist should receive this entry?",
                choices,
            ),
            Self::Database(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                AppError::Conflict("This request is already in use".into()).into_response()
            }
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    kind: MediaKind,
    query: String,
}

async fn search(
    Extension(provider): Extension<Option<TmdbService>>,
    Query(request): Query<Search>,
) -> Result<Json<Vec<MediaMetadata>>, WatchlistError> {
    let query = request.query.trim();
    if query.is_empty() || query.chars().count() > 200 || query.chars().any(char::is_control) {
        return Err(WatchlistError::Validation(
            "Search requires 1-200 characters without control characters".into(),
        ));
    }
    Ok(Json(
        provider
            .ok_or(WatchlistError::ProviderUnavailable)?
            .search(request.kind, query)
            .await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Enrichment {
    tmdb_id: i64,
}

async fn enrich_entry(
    State(state): State<AppState>,
    Extension(provider): Extension<Option<TmdbService>>,
    Path((owner_id, id)): Path<(String, String)>,
    Json(request): Json<Enrichment>,
) -> Result<Json<WatchlistEntry>, WatchlistError> {
    Ok(Json(
        watchlist::enrich_entry(
            &state.db,
            &owner_id,
            &id,
            request.tmdb_id,
            provider.as_ref(),
        )
        .await?,
    ))
}
