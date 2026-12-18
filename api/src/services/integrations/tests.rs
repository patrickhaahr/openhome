use super::*;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, path},
};

struct Harness {
    db: SqlitePool,
    router: Router,
    session: String,
}

impl Harness {
    async fn new(providers: Providers) -> Self {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        sqlx::query("INSERT INTO household_users VALUES ('a','Alex'), ('b','Robin')")
            .execute(&db)
            .await
            .unwrap();
        let session = vault::test_session(&db, "a").await;
        vault::test_session(&db, "b").await;
        let app = router(providers).with_state(AppState {
            db: db.clone(),
            noop_db: db.clone(),
        });
        Self {
            db,
            session,
            router: crate::auth::protect(app, "shared"),
        }
    }

    async fn request(&self, owner: &str, path: &str, input: Value, expected: StatusCode) -> Value {
        let mut builder = Request::builder()
            .method(if path.is_empty() { "GET" } else { "POST" })
            .uri(format!("/api/household-users/{owner}/integrations{path}"))
            .header("authorization", "Bearer shared")
            .header("content-type", "application/json");
        if !self.session.is_empty() {
            builder = builder.header("x-member-session", &self.session);
        }
        let response = self
            .router
            .clone()
            .oneshot(builder.body(Body::from(input.to_string())).unwrap())
            .await
            .unwrap();
        assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");
        let status = response.status();
        let body = to_bytes(response.into_body(), 65536).await.unwrap();
        let text = std::str::from_utf8(&body).unwrap();
        assert!(!text.contains("private-token"));
        assert!(!text.contains("fixture-a"));
        assert_eq!(status, expected, "{text}");
        serde_json::from_slice(&body).unwrap()
    }
}

#[tokio::test]
async fn bearer_and_picker_do_not_authorize_management_and_lock_ends_the_session() {
    let mut h = Harness::new(Providers::default()).await;
    h.session.clear();
    h.request("a", "", json!({}), StatusCode::UNAUTHORIZED)
        .await;
    h.request(
        "a",
        "/hardcover/connect",
        json!({"token":"private-token"}),
        StatusCode::UNAUTHORIZED,
    )
    .await;
    let issued = h
        .request(
            "a",
            "/verify",
            json!({"code":vault::test_code("a")}),
            StatusCode::OK,
        )
        .await;
    h.session = issued["session"].as_str().unwrap().to_owned();
    for path in [
        "",
        "/trakt/start",
        "/anilist/callback",
        "/hardcover/disconnect",
        "/metron/test",
        "/hardcover/sync",
        "/lock",
    ] {
        h.request("b", path, json!({}), StatusCode::UNAUTHORIZED)
            .await;
    }
    let status = h.request("a", "", json!({}), StatusCode::OK).await;
    assert_eq!(status[0]["state"], "permission_required");
    h.request(
        "a",
        "/anilist/start",
        json!({}),
        StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
    h.request(
        "a",
        "/metron/connect",
        json!({"private-token":true}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    h.request("a", "/lock", json!({}), StatusCode::OK).await;
    h.request("a", "", json!({}), StatusCode::UNAUTHORIZED)
        .await;
}

#[tokio::test]
async fn token_replacement_is_tested_before_switching_and_disconnect_preserves_progress() {
    let server = MockServer::start().await;
    Mock::given(path("/hardcover"))
        .and(header("authorization", "Bearer private-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":{"me":[{"id":42}]}})))
        .mount(&server)
        .await;
    let mut h = Harness::new(Providers::fixture(&server.uri())).await;
    h.request(
        "a",
        "/hardcover/connect",
        json!({"token":"Bearer private-token"}),
        StatusCode::OK,
    )
    .await;
    let status = h.request("a", "", json!({}), StatusCode::OK).await;
    assert_eq!(status[1]["state"], "connected");
    assert!(status[1]["last_success"].is_string());
    let bound: String = sqlx::query_scalar(
        "SELECT account FROM reading_connections WHERE owner_id='a' AND provider='hardcover'",
    )
    .fetch_one(&h.db)
    .await
    .unwrap();
    assert_eq!(bound, "42");
    let alex = std::mem::replace(&mut h.session, vault::test_session(&h.db, "b").await);
    h.request(
        "b",
        "/hardcover/connect",
        json!({"token":"private-token"}),
        StatusCode::CONFLICT,
    )
    .await;
    assert!(
        vault::load(&h.db, "b", "hardcover")
            .await
            .unwrap()
            .is_none()
    );
    h.session = alex;
    h.request(
        "a",
        "/hardcover/connect",
        json!({"token":"invalid"}),
        StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
    let status = h.request("a", "", json!({}), StatusCode::OK).await;
    assert_eq!(status[1]["state"], "connected");
    assert!(status[1]["error"].is_string());
    h.request("a", "/hardcover/test", json!({}), StatusCode::OK)
        .await;
    h.request("a", "/hardcover/sync", json!({}), StatusCode::OK)
        .await;
    sqlx::query("INSERT INTO reading_entries(id, owner_id, title, format, unit, status, progress) VALUES ('book','a','Moon','book','page','reading',9)").execute(&h.db).await.unwrap();
    for _ in 0..2 {
        h.request("a", "/hardcover/disconnect", json!({}), StatusCode::OK)
            .await;
    }
    assert!(
        vault::load(&h.db, "a", "hardcover")
            .await
            .unwrap()
            .is_none()
    );
    let progress: i64 = sqlx::query_scalar("SELECT progress FROM reading_entries WHERE id='book'")
        .fetch_one(&h.db)
        .await
        .unwrap();
    assert_eq!(progress, 9);
    let status = h.request("a", "", json!({}), StatusCode::OK).await;
    assert_eq!(status[1]["state"], "disconnected");
}

#[tokio::test]
async fn disconnect_cancels_pending_sign_in_even_after_tracker_permission_is_revoked() {
    let h = Harness::new(Providers::default()).await;
    sqlx::query("INSERT INTO integration_oauth_states VALUES ('a','anilist',x'00',unixepoch()+60), ('b','anilist',x'01',unixepoch()+60)").execute(&h.db).await.unwrap();
    h.request("a", "/anilist/disconnect", json!({}), StatusCode::OK)
        .await;
    let pending: Vec<String> = sqlx::query_scalar("SELECT owner_id FROM integration_oauth_states")
        .fetch_all(&h.db)
        .await
        .unwrap();
    assert_eq!(pending, ["b"]);
}

#[tokio::test]
async fn unauthenticated_requests_never_wait_behind_another_members_provider() {
    let mut h = Harness::new(Providers::default()).await;
    h.session.clear();
    let _guard = MANAGEMENT.lock().await;
    for route in ["/lock", "/anilist/start", "/trakt/disconnect"] {
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            h.request("a", route, json!({}), StatusCode::UNAUTHORIZED),
        )
        .await
        .unwrap();
    }
}
