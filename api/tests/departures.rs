#[path = "common/memory_noop_db.rs"]
mod memory_noop_db;
#[path = "common/send_request.rs"]
mod send_request;
#[path = "common/send_request_with_method.rs"]
mod send_request_with_method;
#[path = "common/test_app_with_db.rs"]
mod test_app_with_db;
#[path = "common/test_app_with_pools.rs"]
mod test_app_with_pools;

use crate::send_request::send_request;
use crate::test_app_with_db::test_app_with_db;
use axum::{Router, http::StatusCode};
use openhome_api::{
    auth::{ApiKey, auth_middleware},
    routes,
    services::departures::DeparturesService,
};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

async fn app(service: Option<DeparturesService>) -> Router {
    let (_, state) = test_app_with_db().await;
    routes::departures::router(service)
        .with_state(state)
        .layer(axum::middleware::from_fn(|req, next| {
            auth_middleware(req, next, ApiKey::new("test-api-key".to_string()))
        }))
}

#[tokio::test]
async fn authenticates_departures_and_reports_absent_configuration() {
    let app = app(None).await;
    let (status, _) = send_request(app.clone(), "/api/departures", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = send_request(app, "/api/departures", Some("test-api-key")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "state": "unavailable", "reason": "missing-configuration" })
    );
}

#[tokio::test]
async fn rejects_a_non_numeric_stop_and_lets_a_stop_override_the_default() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/departures/stop/1001"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let service = DeparturesService::configure(Some(&server.uri()), Some("1000"))
        .unwrap()
        .unwrap();
    let app = app(Some(service)).await;

    let (status, _) = send_request(
        app.clone(),
        "/api/departures?stop=abc",
        Some("test-api-key"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) =
        send_request(app.clone(), "/api/departures?stop=-1", Some("test-api-key")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = send_request(app, "/api/departures?stop=1001", Some("test-api-key")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "available");
    assert_eq!(body["board"]["stop"], json!({ "id": 1001, "name": null }));
    server.verify().await;
}
