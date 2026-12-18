use crate::common::{API_KEY, call_tool, connect, recovery_on_day, serve, start_api, start_mcp};
use axum::Router;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

#[tokio::test]
async fn returns_api_errors_as_tool_errors() {
    let api = start_api().await;
    let client = api.mcp().await;

    let invalid = recovery_on_day(&client, "2026-02-30").await;
    assert_eq!(invalid.is_error, Some(true));
    assert_eq!(
        invalid.structured_content,
        Some(json!({
            "error": "Invalid day '2026-02-30': must be a Europe/Copenhagen calendar date written \
                      YYYY-MM-DD",
            "status": 400,
        }))
    );
    assert_eq!(
        invalid.structured_content,
        Some(api.get("/api/training/days/2026-02-30/recovery").await)
    );

    let escape = recovery_on_day(&client, "../../health").await;
    assert_eq!(escape.is_error, Some(true));
    assert_eq!(escape.structured_content.unwrap()["status"], 400);
    client.cancel().await.unwrap();

    let misconfigured = connect(&start_mcp(&api.url, "wrong-key").await, API_KEY)
        .await
        .unwrap();
    let rejected = recovery_on_day(&misconfigured, "2026-09-14").await;
    assert_eq!(rejected.is_error, Some(true));
    assert_eq!(
        rejected.structured_content,
        Some(json!({"error": "Missing or invalid API key", "status": 401}))
    );
    misconfigured.cancel().await.unwrap();

    let unreachable = connect(&start_mcp("http://127.0.0.1:1", API_KEY).await, API_KEY)
        .await
        .unwrap();
    let down = recovery_on_day(&unreachable, "2026-09-14").await;
    assert_eq!(down.is_error, Some(true));
    assert_eq!(
        down.structured_content,
        Some(json!({"error": "The OpenHome API could not be reached", "status": null}))
    );
    unreachable.cancel().await.unwrap();
}

#[tokio::test]
async fn unexpected_no_content_never_confirms_a_read_or_item_write() {
    let upstream = Router::new().route(
        "/api/{*path}",
        axum::routing::any(|| async { axum::http::StatusCode::NO_CONTENT }),
    );
    let api_url = format!("http://{}", serve(upstream).await);
    let client = connect(&start_mcp(&api_url, API_KEY).await, API_KEY)
        .await
        .unwrap();
    for (tool, args) in [
        (
            "training_context",
            json!({"from_day":"2026-09-14","to_day":"2026-09-14"}),
        ),
        (
            "add_wishlist_item",
            json!({"title":"A jacket","request_id":"missing-receipt"}),
        ),
        (
            "update_watchlist_entry",
            json!({"owner_id":"owner","entry_id":"entry","status":"watching"}),
        ),
        (
            "update_wishlist_item",
            json!({"owner_id":"owner","list_id":"list","item_id":"item","quantity":2}),
        ),
    ] {
        let result = call_tool(&client, tool, args).await;
        assert_eq!(
            result.is_error,
            Some(true),
            "{tool} must not confirm an empty result"
        );
        assert_eq!(result.structured_content.unwrap()["status"], 204);
    }
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn list_tools_wrap_array_results_in_an_items_object() {
    let api = start_api().await;
    let owner = api.add_member("Member A").await;
    let client = api.mcp().await;

    for (tool, expected) in [
        ("household_users", json!({"items": [owner]})),
        ("watchlist_entries", json!({"items": []})),
        ("wishlists", json!({"items": []})),
    ] {
        let result = call_tool(&client, tool, json!({})).await;
        assert_eq!(result.is_error, Some(false), "{tool}");
        assert_eq!(result.structured_content, Some(expected.clone()), "{tool}");
        let text = result.content[0].as_text().unwrap().text.as_str();
        assert_eq!(
            serde_json::from_str::<Value>(text).unwrap(),
            expected,
            "{tool}"
        );
    }
    client.cancel().await.unwrap();
}
