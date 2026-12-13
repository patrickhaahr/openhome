use crate::common::{send_request, send_request_with_method};
use axum::{
    Router,
    http::{Method, StatusCode},
};
use openhome_api::{auth, routes, services::adguard::AdguardService};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

const KEY: &str = "test-api-key";
const BASIC: &str = "Basic dGVzdDp0ZXN0";

fn app(host: Option<&str>) -> Router {
    let service = host.map(|url| AdguardService::new(url, "test", "test", false).unwrap());
    auth::protect(routes::adguard::router(service), KEY)
}

#[tokio::test]
async fn requires_auth_and_reports_unconfigured_protection_for_every_operation() {
    let app = app(None);
    for (action, method, payload) in [
        ("status", Method::GET, None),
        ("enable", Method::POST, None),
        ("disable", Method::POST, None),
        ("pause", Method::POST, Some(json!({"minutes": 5}))),
    ] {
        let uri = format!("/api/adguard/{action}");
        let (status, _) =
            send_request_with_method(app.clone(), &uri, method.clone(), payload.clone(), None)
                .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{action}");
        let (status, error) =
            send_request_with_method(app.clone(), &uri, method, payload, Some(KEY)).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{action}");
        assert_eq!(error["error"], "AdGuard is not configured");
    }
}

#[tokio::test]
async fn rejects_unknown_routes_wrong_methods_and_invalid_durations() {
    let app = app(None);
    for (action, method, payload, expected) in [
        ("undefined", Method::GET, None, StatusCode::NOT_FOUND),
        ("status", Method::POST, None, StatusCode::METHOD_NOT_ALLOWED),
        ("enable", Method::GET, None, StatusCode::METHOD_NOT_ALLOWED),
        (
            "pause",
            Method::POST,
            Some(json!("invalid")),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "pause",
            Method::POST,
            Some(json!({})),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "pause",
            Method::POST,
            Some(json!({"minutes":0})),
            StatusCode::BAD_REQUEST,
        ),
        (
            "pause",
            Method::POST,
            Some(json!({"minutes":1441})),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (status, _) = send_request_with_method(
            app.clone(),
            &format!("/api/adguard/{action}"),
            method,
            payload,
            Some(KEY),
        )
        .await;
        assert_eq!(status, expected, "{action}");
    }
}

#[tokio::test]
async fn sends_the_requested_change_then_reads_back_only_public_status_fields() {
    for (action, payload, command, enabled, duration, until) in [
        ("status", None, None, true, 0, None),
        ("enable", None, Some(json!({"enabled":true})), true, 0, None),
        (
            "disable",
            None,
            Some(json!({"enabled":false})),
            false,
            0,
            None,
        ),
        (
            "pause",
            Some(json!({"minutes":5})),
            Some(json!({"enabled":false,"duration":300_000})),
            false,
            300_000,
            Some("2026-01-15T10:30:00Z"),
        ),
    ] {
        let server = MockServer::start().await;
        let verb = if let Some(command) = command {
            Mock::given(method("POST"))
                .and(path("/control/protection"))
                .and(header("Authorization", BASIC))
                .and(body_json(command))
                .respond_with(ResponseTemplate::new(204))
                .expect(1)
                .mount(&server)
                .await;
            Method::POST
        } else {
            Method::GET
        };
        let expected = json!({
            "version": "v1.5.0",
            "running": true,
            "protection_enabled": enabled,
            "protection_disabled_duration": duration,
            "protection_disabled_until": until,
        });
        let mut upstream = expected.clone();
        upstream["dns_addresses"] = json!(["192.0.2.1"]);
        Mock::given(method("GET"))
            .and(path("/control/status"))
            .and(header("Authorization", BASIC))
            .respond_with(ResponseTemplate::new(200).set_body_json(upstream))
            .expect(1)
            .mount(&server)
            .await;

        let (status, body) = send_request_with_method(
            app(Some(&format!("{}/", server.uri()))),
            &format!("/api/adguard/{action}"),
            verb,
            payload,
            Some(KEY),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{action}");
        assert_eq!(body, expected, "{action}");
        assert_eq!(
            server
                .received_requests()
                .await
                .unwrap()
                .last()
                .unwrap()
                .url
                .path(),
            "/control/status"
        );
    }
}

#[tokio::test]
async fn upstream_failures_do_not_leak_private_resolver_details() {
    let server = MockServer::start().await;
    for (verb, route, status) in [
        ("POST", "/control/protection", 500),
        ("GET", "/control/status", 200),
    ] {
        Mock::given(method(verb))
            .and(path(route))
            .respond_with(ResponseTemplate::new(status).set_body_string("private resolver error"))
            .expect(1)
            .mount(&server)
            .await;
    }
    let app = app(Some(&server.uri()));
    let response = send_request_with_method(
        app.clone(),
        "/api/adguard/enable",
        Method::POST,
        None,
        Some(KEY),
    )
    .await;
    let read = send_request(app, "/api/adguard/status", Some(KEY)).await;
    for (status, body) in [response, read] {
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            body,
            json!({"error":"An internal error occurred","status":500})
        );
    }
}

#[tokio::test]
async fn rejected_provider_credentials_are_reported_as_unavailable() {
    let server = MockServer::start().await;
    for (verb, path_name) in [("GET", "status"), ("POST", "protection")] {
        Mock::given(method(verb))
            .and(path(format!("/control/{path_name}")))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;
    }
    let app = app(Some(&server.uri()));
    for (verb, action) in [(Method::GET, "status"), (Method::POST, "enable")] {
        let (status, body) = send_request_with_method(
            app.clone(),
            &format!("/api/adguard/{action}"),
            verb,
            None,
            Some(KEY),
        )
        .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"], "AdGuard rejected the configured credentials");
    }
}
