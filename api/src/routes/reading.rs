use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::{get, patch, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AppState,
    error::Result,
    routes::creation_response,
    services::reading::{
        self, AddEntry, AddList, EditEntry, Entry, Library, List,
        catalog::{self, Application, Catalog, Correction},
        chapters, imports,
        providers::Providers,
        query::{Filter, filter},
    },
};

pub fn router(providers: Providers) -> Router<AppState> {
    Router::new()
        .nest(
            "/api/household-users/{owner_id}/reading",
            Router::new()
                .route("/", get(library))
                .route("/entries", post(add_entry))
                .route("/entries/{id}", patch(edit_entry))
                .route(
                    "/entries/{id}/chapters",
                    get(read_chapters).put(set_chapter),
                )
                .route("/lists", post(add_list))
                .route("/lists/{id}", put(replace_order))
                .route(
                    "/goodreads",
                    post(goodreads).layer(DefaultBodyLimit::max(10 * 1024 * 1024)),
                )
                .route("/catalog", get(search))
                .route("/catalog/{provider}/{id}", get(detail))
                .route("/catalog/apply", post(apply))
                .route("/entries/{id}/metadata", patch(correct))
                .route("/metron", get(metron))
                .layer(Extension(providers.clone())),
        )
        .merge(reading::sync::router(providers))
}

async fn library(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Query(query): Query<Filter>,
) -> Result<Json<Library>> {
    Ok(Json(filter(
        reading::library(&state.db, &owner).await?,
        query,
    )?))
}

async fn add_entry(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Json(input): Json<AddEntry>,
) -> Result<(StatusCode, Json<Value>)> {
    let (entry, replayed) = reading::add_entry(&state.db, &owner, input).await?;
    Ok(creation_response(
        replayed,
        json!({ "entry": entry, "replayed": replayed }),
    ))
}

async fn edit_entry(
    State(state): State<AppState>,
    Path((owner, id)): Path<(String, String)>,
    Json(edit): Json<EditEntry>,
) -> Result<Json<Entry>> {
    Ok(Json(
        reading::edit_entry(&state.db, &owner, &id, edit).await?,
    ))
}

async fn read_chapters(
    State(state): State<AppState>,
    Path((owner, id)): Path<(String, String)>,
) -> Result<Json<chapters::Snapshot>> {
    Ok(Json(chapters::read(&state.db, &owner, &id).await?))
}

async fn set_chapter(
    State(state): State<AppState>,
    Path((owner, id)): Path<(String, String)>,
    Json(mark): Json<chapters::Mark>,
) -> Result<Json<chapters::Snapshot>> {
    Ok(Json(chapters::set(&state.db, &owner, &id, mark).await?))
}

async fn add_list(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Json(input): Json<AddList>,
) -> Result<(StatusCode, Json<Value>)> {
    let (list, replayed) = reading::add_list(&state.db, &owner, input).await?;
    Ok(creation_response(
        replayed,
        json!({ "list": list, "replayed": replayed }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Order {
    expected_entry_ids: Vec<String>,
    entry_ids: Vec<String>,
}

async fn replace_order(
    State(state): State<AppState>,
    Path((owner, id)): Path<(String, String)>,
    Json(order): Json<Order>,
) -> Result<Json<List>> {
    Ok(Json(
        reading::replace_order(
            &state.db,
            &owner,
            &id,
            &order.expected_entry_ids,
            order.entry_ids,
        )
        .await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Import {
    csv: String,
}

async fn goodreads(
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Json(input): Json<Import>,
) -> Result<Json<Value>> {
    reading::require_owner(&state.db, &owner).await?;
    Ok(Json(
        imports::goodreads(&state.db, &owner, &input.csv).await?,
    ))
}

#[derive(Deserialize)]
struct Lookup {
    q: String,
}

async fn metron(
    Extension(providers): Extension<Providers>,
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Query(query): Query<Lookup>,
) -> Result<Json<Value>> {
    reading::require_owner(&state.db, &owner).await?;
    Ok(Json(
        imports::metron(
            &providers.for_services(&state.db, &owner, &["metron"]).await,
            &owner,
            &query.q,
        )
        .await?,
    ))
}

#[derive(Deserialize)]
struct Search {
    provider: String,
    q: String,
}

async fn search(
    Extension(providers): Extension<Providers>,
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Query(query): Query<Search>,
) -> Result<Json<Value>> {
    let catalog = Catalog {
        db: &state.db,
        providers: &providers,
        owner: &owner,
        provider: &query.provider,
    };
    Ok(Json(json!({"results":catalog.search(&query.q).await?})))
}

#[derive(Deserialize)]
struct Edition {
    edition_id: Option<String>,
}

async fn detail(
    Extension(providers): Extension<Providers>,
    State(state): State<AppState>,
    Path((owner, provider, id)): Path<(String, String, String)>,
    Query(query): Query<Edition>,
) -> Result<Json<Value>> {
    let catalog = Catalog {
        db: &state.db,
        providers: &providers,
        owner: &owner,
        provider: &provider,
    };
    Ok(Json(json!(
        catalog.detail(&id, query.edition_id.as_deref()).await?
    )))
}

async fn apply(
    Extension(providers): Extension<Providers>,
    State(state): State<AppState>,
    Path(owner): Path<String>,
    Json(input): Json<Application>,
) -> Result<(StatusCode, Json<Value>)> {
    let (entry, replayed) = catalog::apply(&state.db, &providers, &owner, input).await?;
    Ok(creation_response(
        replayed,
        json!({"entry":entry,"replayed":replayed}),
    ))
}

async fn correct(
    State(state): State<AppState>,
    Path((owner, id)): Path<(String, String)>,
    Json(input): Json<Correction>,
) -> Result<Json<Entry>> {
    Ok(Json(catalog::correct(&state.db, &owner, &id, input).await?))
}
