use serde_json::Value;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, header, method},
};

use super::*;

async fn exchange(server: &MockServer, variables: Value, data: Value) {
    Mock::given(method("POST"))
        .and(header("Authorization", "Bearer synthetic"))
        .and(body_partial_json(json!({"variables": variables})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": data})))
        .up_to_n_times(1)
        .expect(1)
        .mount(server)
        .await;
}

fn book(id: i64, status: i64) -> Value {
    json!({
        "id": id, "book_id": id + 500, "status_id": status,
        "book": {"title": "North Wind", "pages": 204},
        "edition": {"pages": 203},
        "user_book_reads": [{
            "id": id + 1000, "progress_pages": 27, "edition": {"pages": 202},
            "finished_at": (status == 3).then_some("2025-01-02")
        }]
    })
}

#[tokio::test]
async fn paginates_then_updates_the_active_read_and_finishes_the_library_entry() {
    let server = MockServer::start().await;
    let books: Vec<_> = (1..=100).map(|id| book(id, 2)).collect();
    exchange(
        &server,
        json!({"after": 0}),
        json!({"me": [{"id": 7, "user_books": books}]}),
    )
    .await;
    exchange(
        &server,
        json!({"after": 100}),
        json!({"me": [{"id": 7, "user_books": [book(101, 3)]}]}),
    )
    .await;
    let client = Client::new();
    let url = server.uri();
    let library = pull(&client, &url, "synthetic").await.unwrap();
    assert_eq!(library.account, "7");
    assert_eq!(library.entries.len(), 101);
    let entry = &library.entries[0];
    assert_eq!(entry.media_id, "501");
    assert_eq!(entry.status, "reading");
    assert_eq!(entry.progress, 27);
    assert_eq!(entry.total, Some(202));
    assert_eq!(library.entries[100].status, "complete");
    assert_eq!(library.entries[100].progress, 202);
    exchange(
        &server,
        json!({"id": 1001, "pages": 19}),
        json!({"update_user_book_read": {"error": null, "user_book_read": {"id": 1001, "progress_pages": 19}}}),
    )
    .await;
    push(&client, &url, "synthetic", entry, "reading", 19)
        .await
        .unwrap();
    assert!(matches!(
        push(&client, &url, "synthetic", entry, "reading", 202).await,
        Err(Failure::Invalid)
    ));
    exchange(
        &server,
        json!({"id": 1, "status": 3}),
        json!({"update_user_book": {"error": null, "user_book": book(1, 3)}}),
    )
    .await;
    push(&client, &url, "synthetic", entry, "complete", 202)
        .await
        .unwrap();
    assert_eq!(server.received_requests().await.unwrap().len(), 4);
}

#[tokio::test]
async fn uses_the_new_read_on_reread_and_skips_an_already_applied_retry() {
    let server = MockServer::start().await;
    let finished: UserBook = serde_json::from_value(book(1, 3)).unwrap();
    let mut resumed = book(1, 2);
    resumed["user_book_reads"][0]["id"] = json!(7001);
    resumed["user_book_reads"][0]["progress_pages"] = json!(0);
    exchange(
        &server,
        json!({"id": 1, "status": 2}),
        json!({"update_user_book": {"error": null, "user_book": resumed}}),
    )
    .await;
    exchange(
        &server,
        json!({"id": 7001, "pages": 9}),
        json!({"update_user_book_read": {"error": null, "user_book_read": {"id": 7001, "progress_pages": 9}}}),
    )
    .await;
    let client = Client::new();
    let url = server.uri();
    let entry = finished.into_remote().unwrap();
    push(&client, &url, "synthetic", &entry, "reading", 9)
        .await
        .unwrap();
    resumed["user_book_reads"][0]["progress_pages"] = json!(9);
    let updated: UserBook = serde_json::from_value(resumed).unwrap();
    let entry = updated.into_remote().unwrap();
    push(&client, &url, "synthetic", &entry, "reading", 9)
        .await
        .unwrap();
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn refuses_to_acknowledge_a_failed_mutation() {
    let server = MockServer::start().await;
    exchange(
        &server,
        json!({"id": 1, "status": 3}),
        json!({"update_user_book": {"error": "failed", "user_book": null}}),
    )
    .await;
    let reading: UserBook = serde_json::from_value(book(1, 2)).unwrap();
    let entry = reading.into_remote().unwrap();
    assert!(matches!(
        push(
            &Client::new(),
            &server.uri(),
            "synthetic",
            &entry,
            "complete",
            202
        )
        .await,
        Err(Failure::Invalid)
    ));
}

#[tokio::test]
async fn creates_the_selected_edition_only_when_no_status_exists() {
    let server = MockServer::start().await;
    let url = server.uri();
    let client = Client::new();
    exchange(
        &server,
        json!({"book":57}),
        json!({"me":[{"id":7,"user_books":[{"id":11}]}]}),
    )
    .await;
    exchange(
        &server,
        json!({"book":55}),
        json!({"me":[{"id":7,"user_books":[]}]}),
    )
    .await;
    assert!(!absent(&client, &url, "synthetic", 7, 57).await.unwrap());
    assert!(absent(&client, &url, "synthetic", 7, 55).await.unwrap());
    exchange(&server, json!({"book":55,"status":2,"edition":551}),
        json!({"insert_user_book":{"error":null,"user_book":{"book_id":55,"status_id":2,"edition_id":551}}})).await;
    create(&client, &url, "synthetic", 55, Some(551), "reading")
        .await
        .unwrap();
}
