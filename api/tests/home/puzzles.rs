use crate::common::{send_request, send_request_with_method};
use axum::http::{Method, StatusCode};
use openhome_api::{auth, routes};
use serde_json::json;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

#[tokio::test]
async fn authenticated_puzzles_keep_the_solution_server_side_and_validate_the_line() {
    let server = MockServer::start().await;
    let app = auth::protect(
        routes::puzzles::router(server.uri(), None, false).unwrap(),
        "key",
    );
    Mock::given(path("/daily")).respond_with(ResponseTemplate::new(200).set_body_json(json!({
        "game":{"pgn":"e4 e5 Bc4 Nc6"},"puzzle":{"id":"prime","rating":1000,"themes":["mateIn2"],"solution":["d1h5","g8f6","h5f7"]}
    }))).expect(1).mount(&server).await;
    let daily = "/api/puzzles/daily";
    assert_eq!(
        send_request(app.clone(), daily, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    let key = Some("key");
    let (status, puzzle) = send_request(app.clone(), daily, key).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(puzzle["id"], "prime");
    assert!(!puzzle.to_string().contains("h5"));
    assert_eq!(send_request(app.clone(), daily, key).await.1, puzzle);
    let guess = |moves| {
        send_request_with_method(
            app.clone(),
            "/api/puzzles/prime/guess",
            Method::POST,
            Some(json!({"moves":moves})),
            key,
        )
    };
    assert_eq!(guess(json!(["a2a3"])).await.1["fen"], puzzle["fen"]);
    let (_, first) = guess(json!(["d1h5"])).await;
    assert_eq!(first["reply"], "g8f6");
    assert_ne!(first["fen"], puzzle["fen"]);
    assert_eq!(
        guess(json!(["a2a3", "g8f6", "h5f7"])).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        guess(json!(["d1h5", "g8f6", "h5f7"])).await.1["solved"],
        true
    );
    assert_eq!(
        send_request(app, "/api/puzzles/prime/solution", key)
            .await
            .1["moves"],
        json!(["d1h5", "g8f6", "h5f7"])
    );
}

#[tokio::test]
async fn invalid_games_and_rate_limits_are_recoverable() {
    let server = MockServer::start().await;
    let app = auth::protect(
        routes::puzzles::router(server.uri(), None, false).unwrap(),
        "key",
    );
    Mock::given(path("/daily")).respond_with(ResponseTemplate::new(200).set_body_json(json!({
        "game":{"pgn":"e5"},"puzzle":{"id":"prime","rating":1000,"themes":[],"solution":["e7e5"]}
    }))).expect(1).mount(&server).await;
    Mock::given(path("/next"))
        .respond_with(ResponseTemplate::new(429))
        .expect(1)
        .mount(&server)
        .await;
    for (route, status) in [
        ("daily", StatusCode::SERVICE_UNAVAILABLE),
        ("next", StatusCode::TOO_MANY_REQUESTS),
        ("next", StatusCode::TOO_MANY_REQUESTS),
        ("daily", StatusCode::TOO_MANY_REQUESTS),
    ] {
        assert_eq!(
            send_request(app.clone(), &format!("/api/puzzles/{route}"), Some("key"))
                .await
                .0,
            status
        );
    }
}

#[tokio::test]
async fn lichess_token_is_only_sent_for_personalized_puzzles() {
    use wiremock::matchers::{header, header_exists};
    let server = MockServer::start().await;
    let app = auth::protect(
        routes::puzzles::router(server.uri(), Some("private-test-token".into()), false).unwrap(),
        "key",
    );
    let payload = json!({"game":{"pgn":"e4 e5 Bc4 Nc6"},"puzzle":{"id":"prime","rating":1000,"themes":[],"solution":["d1h5"]}});
    Mock::given(path("/daily"))
        .and(|req: &wiremock::Request| !req.headers.contains_key("authorization"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&payload))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/next"))
        .and(header("authorization", "Bearer private-test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&payload))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/next"))
        .and(header_exists("authorization"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    for (kind, personalized) in [("daily", false), ("next", true)] {
        let (status, body) =
            send_request(app.clone(), &format!("/api/puzzles/{kind}"), Some("key")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["personalized"], personalized);
        assert!(!body.to_string().contains("private-test-token"));
    }
    assert_eq!(
        send_request(app, "/api/puzzles/next", Some("key")).await.0,
        StatusCode::FAILED_DEPENDENCY
    );
}

#[tokio::test]
async fn rated_attempts_submit_once_only_after_a_decisive_legal_move_or_reveal() {
    use wiremock::matchers::{body_json, header, method, query_param};
    for (action, status, expected) in [
        ("win", 200, "won"),
        ("miss", 200, "lost"),
        ("reveal", 200, "lost"),
        ("win", 500, "unknown"),
        ("win", 429, "unsent"),
    ] {
        let server = MockServer::start().await;
        let app = auth::protect(
            routes::puzzles::router(server.uri(), Some("test-token".into()), true).unwrap(),
            "key",
        );
        Mock::given(path("/next")).and(header("authorization","Bearer test-token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "game":{"pgn":"e4 e5 Bc4 Nc6"},"puzzle":{"id":"prime","rating":1000,"themes":[],"solution":["d1h5","g8f6","h5f7"]}
            }))).expect(1).mount(&server).await;
        let win = action == "win";
        Mock::given(path("/batch/mix"))
            .and(query_param("nb", "0"))
            .and(method("POST"))
            .and(header("authorization", "Bearer test-token"))
            .and(body_json(
                json!({"solutions":[{"id":"prime","win":win,"rated":true}]}),
            ))
            .respond_with(
                ResponseTemplate::new(status)
                    .set_body_json(json!({"rounds":[{"id":"prime","win":win}]})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let post = async |route: String, body| {
            send_request_with_method(app.clone(), &route, Method::POST, Some(body), Some("key"))
                .await
        };
        let (_, start) = post("/api/puzzles/rated".to_string(), json!({})).await;
        let id = start["id"].as_str().unwrap();
        assert_ne!(id, "prime");
        let guess = |moves| post(format!("/api/puzzles/{id}/guess"), json!({"moves":moves}));
        let solution = format!("/api/puzzles/{id}/solution");
        assert_eq!(
            send_request(app.clone(), &solution, Some("key")).await.0,
            StatusCode::BAD_REQUEST
        );
        let full = json!(["d1h5", "g8f6", "h5f7"]);
        assert_eq!(guess(full.clone()).await.0, StatusCode::BAD_REQUEST);
        assert_eq!(guess(json!(["a2a7"])).await.1["illegal"], true);
        assert_eq!(guess(json!(["d1h5"])).await.1["reply"], "g8f6");
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
        let (_, outcome) = match action {
            "miss" => guess(json!(["d1h5", "g8f6", "a2a3"])).await,
            "reveal" => post(solution.clone(), json!({})).await,
            _ => guess(full.clone()).await,
        };
        assert_eq!(outcome["rating"], expected);
        assert_eq!(guess(full).await.1["rating"], expected);
        assert_eq!(post(solution, json!({})).await.1["rating"], expected);
    }
}
