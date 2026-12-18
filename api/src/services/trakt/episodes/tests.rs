use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;

async fn setup() -> AppState {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO household_users VALUES ('a','Alex'),('b','Robin');
         INSERT INTO watchlist_entries(id,owner_id,kind,title,date_added) VALUES
          ('film','a','movie','Film','2026-01-01'),('show','a','series','Show','2026-01-01');
         INSERT INTO trakt_connections(owner_id,account,generation,state,next_at)
          VALUES ('a','current','gen','connected',500);",
    )
    .execute(&db)
    .await
    .unwrap();
    AppState {
        noop_db: db.clone(),
        db,
    }
}

async fn call(
    state: &AppState,
    owner: &str,
    path: &str,
    body: Value,
    expected: StatusCode,
) -> Value {
    let response = crate::routes::watchlist::router(None)
        .with_state(state.clone())
        .oneshot(
            Request::builder()
                .uri(format!("/api/household-users/{owner}/watchlist/{path}"))
                .method(if body.is_null() { "GET" } else { "POST" })
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), expected);
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn explicit_episodes_are_ordered_idempotent_and_owner_scoped() {
    let state = setup().await;
    let path = "entries/show/episodes";
    for (owner, route, season, episode, expected) in [
        ("b", path, 1, 1, StatusCode::NOT_FOUND),
        ("a", "entries/film/episodes", 1, 1, StatusCode::BAD_REQUEST),
        ("a", path, -1, 1, StatusCode::BAD_REQUEST),
        ("a", path, 1, 0, StatusCode::BAD_REQUEST),
        ("a", path, 1, 65536, StatusCode::BAD_REQUEST),
        ("a", path, 2, 4, StatusCode::OK),
        ("a", path, 2, 4, StatusCode::OK),
        ("a", path, 0, 3, StatusCode::OK),
    ] {
        call(
            &state,
            owner,
            route,
            json!({"season":season,"episode":episode}),
            expected,
        )
        .await;
    }
    let entries = call(&state, "a", "tracking", Value::Null, StatusCode::OK).await;
    assert_eq!(entries[0]["episodes"], json!([]));
    assert_eq!(
        entries[1]["episodes"],
        json!([{"season":0,"episode":3},{"season":2,"episode":4}])
    );
    assert_eq!(
        call(&state, "b", "tracking", Value::Null, StatusCode::OK).await,
        json!([])
    );
    let row: (String, i64) = sqlx::query_as(
        "SELECT status,next_at FROM watchlist_entries JOIN trakt_connections USING(owner_id)
         WHERE id='show'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(row, ("watching".into(), 0));
    sqlx::raw_sql(
        "UPDATE watchlist_entries SET status='completed', completion_date='2026-01-02' WHERE id='show';
         UPDATE trakt_connections SET state='retrying', attempts=2, next_at=700;",
    )
    .execute(&state.db)
    .await
    .unwrap();
    let result = call(
        &state,
        "a",
        path,
        json!({"season":2,"episode":9}),
        StatusCode::OK,
    )
    .await;
    assert_eq!(result["episodes"].as_array().unwrap().len(), 3);
    let row: (String, i64) = sqlx::query_as(
        "SELECT status,next_at FROM watchlist_entries JOIN trakt_connections USING(owner_id)
         WHERE id='show'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(row, ("completed".into(), 700));
}

#[tokio::test]
async fn only_the_current_account_and_conflict_can_be_resolved_once() {
    let state = setup().await;
    sqlx::raw_sql(
        "INSERT INTO trakt_points(owner_id,account,entry_id,status,episode_count,remote,ignored,conflict,conflict_id)
         VALUES ('a','old','show','planned',0,'{}','{}','Old','obsolete'),
                ('a','current','show','planned',0,'{}','{}','Latest','active');",
    )
    .execute(&state.db)
    .await
    .unwrap();
    let status = call(&state, "a", "sync", Value::Null, StatusCode::OK).await;
    assert_eq!(status, json!({"state":"connected","last_success":null}));
    let entries = call(&state, "a", "tracking", Value::Null, StatusCode::OK).await;
    assert_eq!(entries[1]["conflict"], "Latest");
    assert_eq!(entries[1]["conflict_id"], "active");
    let member = vault::test_session(&state.db, "a").await;
    let other = vault::test_session(&state.db, "b").await;
    for (session, id, expected) in [
        ("", "active", StatusCode::UNAUTHORIZED),
        (other.as_str(), "active", StatusCode::UNAUTHORIZED),
        (member.as_str(), "obsolete", StatusCode::CONFLICT),
        (member.as_str(), "active", StatusCode::NO_CONTENT),
        (member.as_str(), "active", StatusCode::CONFLICT),
    ] {
        let response = crate::routes::watchlist::router(None)
            .with_state(state.clone())
            .oneshot(
                Request::post("/api/household-users/a/watchlist/entries/show/resolve")
                    .header("content-type", "application/json")
                    .header("x-member-session", session)
                    .body(Body::from(
                        json!({"choice":"local","conflict_id":id}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
    }
    let entries = call(&state, "a", "tracking", Value::Null, StatusCode::OK).await;
    assert_eq!(entries[1]["conflict"], Value::Null);
}

#[tokio::test]
async fn linked_series_validate_new_watches_against_the_exact_tmdb_episode() {
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

    let state = setup().await;
    sqlx::query("UPDATE watchlist_entries SET tmdb_id=42 WHERE id='show'")
        .execute(&state.db)
        .await
        .unwrap();
    let server = MockServer::start().await;
    for (number, response) in [
        (
            1,
            ResponseTemplate::new(200).set_body_json(json!({
                "show_id":42, "season_number":1, "episode_number":1, "id":99
            })),
        ),
        (2, ResponseTemplate::new(404)),
        (
            3,
            ResponseTemplate::new(200).set_body_json(json!({
                "show_id":42, "season_number":1, "episode_number":2, "id":100
            })),
        ),
        (4, ResponseTemplate::new(503)),
    ] {
        Mock::given(path(format!("/tv/42/season/1/episode/{number}")))
            .respond_with(response)
            .expect(1)
            .mount(&server)
            .await;
    }
    let provider = TmdbService::new("fixture", server.uri().parse().unwrap()).unwrap();
    let app = crate::routes::watchlist::router(Some(provider)).with_state(state.clone());
    for (episode, expected) in [
        (2, StatusCode::BAD_REQUEST),
        (3, StatusCode::SERVICE_UNAVAILABLE),
        (4, StatusCode::SERVICE_UNAVAILABLE),
        (1, StatusCode::OK),
        (1, StatusCode::OK),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/household-users/a/watchlist/entries/show/episodes")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"season":1,"episode":episode}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
    }
    let entries = call(&state, "a", "tracking", Value::Null, StatusCode::OK).await;
    assert_eq!(entries[1]["episodes"], json!([{"season":1,"episode":1}]));
    call(
        &state,
        "a",
        "entries/show/episodes",
        json!({"season":0,"episode":1}),
        StatusCode::OK,
    )
    .await;
}
