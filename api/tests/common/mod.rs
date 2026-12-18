use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
};
use openhome_api::{
    AppState, auth, routes,
    services::{noop_push, reading::providers::Providers},
};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use tower::ServiceExt;

pub const API_KEY: &str = "test-api-key";

pub async fn memory_noop_db() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    noop_push::initialize(&pool).await.unwrap();
    pool
}

pub async fn test_app() -> Router {
    test_app_with_db().await.0
}

pub async fn test_app_with_db() -> (Router, AppState) {
    let db = SqlitePool::connect(":memory:").await.unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    test_app_with_pools(db, memory_noop_db().await)
}

pub fn test_app_with_pool(db: SqlitePool) -> (Router, AppState) {
    let noop_db = SqlitePool::connect_lazy("sqlite::memory:").unwrap();
    test_app_with_pools(db, noop_db)
}

pub fn test_app_with_pools(db: SqlitePool, noop_db: SqlitePool) -> (Router, AppState) {
    let state = AppState { db, noop_db };
    let app = routes::health::router()
        .merge(routes::fitness_and_training())
        .merge(routes::wishlist::router(None))
        .merge(routes::reading::router(Providers::default()))
        .merge(routes::watchlist::router(None))
        .merge(routes::important_dates::router())
        .with_state(state.clone());
    (auth::protect(app, API_KEY), state)
}

pub async fn request(
    app: &Router,
    method: Method,
    path: &str,
    body: impl Into<Option<Value>>,
) -> (StatusCode, Value) {
    send_request_with_method(app.clone(), path, method, body.into(), Some(API_KEY)).await
}

pub async fn owner(app: &Router, name: &str) -> Value {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/household-users",
        json!({"name": name}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body
}

pub async fn owner_id(app: &Router, name: &str) -> String {
    owner(app, name).await["id"].as_str().unwrap().to_owned()
}

pub async fn send_request(
    app: Router,
    uri: &str,
    authorization: Option<&str>,
) -> (StatusCode, Value) {
    send_request_with_method(app, uri, Method::GET, None, authorization).await
}

pub async fn send_request_with_method(
    app: Router,
    uri: &str,
    method: Method,
    body: Option<Value>,
    authorization: Option<&str>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(key) = authorization {
        request = request.header(http::header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let body = if let Some(value) = body {
        request = request.header(http::header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&value).unwrap())
    } else {
        Body::empty()
    };
    let response = app.oneshot(request.body(body).unwrap()).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap_or_default())
}
