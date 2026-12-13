use crate::common::{send_request, test_app_with_db};
use axum::{Router, http::StatusCode};
use openhome_api::{auth, routes, services::weather::WeatherService};

async fn app(service: Option<WeatherService>) -> Router {
    let (_, state) = test_app_with_db().await;
    auth::protect(
        routes::weather::router(service).with_state(state),
        "test-api-key",
    )
}

#[tokio::test]
async fn authenticates_weather_and_reports_absent_location_without_conditions() {
    let app = app(None).await;
    let (status, _) = send_request(app.clone(), "/api/weather", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = send_request(app, "/api/weather", Some("test-api-key")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        serde_json::json!({ "state": "unavailable", "reason": "missing-configuration" })
    );
}
