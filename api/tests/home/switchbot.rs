use crate::common::send_request_with_method;
use axum::Router;
use http::{Method, StatusCode};
use openhome_api::{auth, routes, services::switchbot::SwitchbotService};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: Option<&str> = Some("test-api-key");

fn app(host: Option<&str>) -> Router {
    let service = host.map(|url| SwitchbotService::new(url).unwrap());
    auth::protect(routes::switchbot::router(service), "test-api-key")
}

#[tokio::test]
async fn both_commands_require_authentication_post_and_a_configured_device() {
    let app = app(None);
    for route in ["/api/lights/on", "/api/lights/off"] {
        for (method, key, expected) in [
            (Method::POST, None, StatusCode::UNAUTHORIZED),
            (Method::GET, KEY, StatusCode::METHOD_NOT_ALLOWED),
            (Method::POST, KEY, StatusCode::SERVICE_UNAVAILABLE),
        ] {
            let (status, body) =
                send_request_with_method(app.clone(), route, method, None, key).await;
            assert_eq!(status, expected, "{route}");
            if status == StatusCode::SERVICE_UNAVAILABLE {
                assert_eq!(body["error"], "SwitchBot service is not configured");
            }
        }
    }
}

#[tokio::test]
async fn commands_reach_the_matching_switchbot_endpoint_once() {
    let server = MockServer::start().await;
    let app = app(Some(&format!("{}/", server.uri())));
    for command in ["on", "off"] {
        let reply = json!({"message": format!("Light switched {command}")});
        Mock::given(method("POST"))
            .and(path(format!("/lights/{command}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(&reply))
            .expect(1)
            .mount(&server)
            .await;
        let (status, body) = send_request_with_method(
            app.clone(),
            &format!("/api/lights/{command}"),
            Method::POST,
            None,
            KEY,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, reply);
    }
}

#[tokio::test]
async fn only_availability_errors_are_forwarded_from_the_bridge() {
    let server = MockServer::start().await;
    let app = app(Some(&server.uri()));
    for (upstream, expected) in [(502, 503), (503, 503), (504, 503), (400, 500), (404, 500)] {
        server.reset().await;
        Mock::given(method("POST"))
            .and(path("/lights/on"))
            .respond_with(
                ResponseTemplate::new(upstream)
                    .set_body_json(json!({"error":"SwitchBot unavailable"})),
            )
            .mount(&server)
            .await;
        let (status, body) =
            send_request_with_method(app.clone(), "/api/lights/on", Method::POST, None, KEY).await;
        assert_eq!(status.as_u16(), expected);
        let message = if expected == 503 {
            "SwitchBot unavailable"
        } else {
            "An internal error occurred"
        };
        assert_eq!(body["error"], message);
    }
}
