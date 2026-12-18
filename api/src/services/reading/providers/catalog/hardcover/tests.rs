use super::*;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, header, method},
};

async fn respond(server: &MockServer, variables: Value, data: Value) {
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer fixture"))
        .and(body_partial_json(json!({"variables": variables})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":data})))
        .expect(1)
        .mount(server)
        .await;
}

fn books() -> Value {
    json!({"books":[
        {"id":22,"title":"Harbour","editions":[]},
        {"id":55,"title":"The Glass Harbour","rating":"4.28","pages":320,
         "description":"An island cartographer.", "release_date":"2024-06-11",
         "image":{"url":"https://assets.hardcover.app/books/55/cover.jpg"},
         "contributions":[{"author":{"name":"Mira Holt"}}],
         "taggable_counts":[{"tag":{"tag":"Fantasy"}}],
         "featured_book_series":{"position":1.5,"series":{"name":"The Tide Atlas"}},
         "editions":[
            {"id":551,"pages":320,"isbn_13":"9780000000552","isbn_10":"0000000558"},
            {"id":552,"pages":352,"isbn_13":"9780000000569","isbn_10":"0000000566",
             "edition_format":"Paperback","language":{"language":"English"},
             "publisher":{"name":"Cairn Press"},"release_date":"2025-03-08"}
         ]}
    ]})
}

#[tokio::test]
async fn title_search_keeps_search_rank_and_distinct_editions_with_one_batched_lookup() {
    let server = MockServer::start().await;
    respond(
        &server,
        json!({"q":"Harbour"}),
        json!({"search":{"ids":[55,22]}}),
    )
    .await;
    respond(&server, json!({"where":{"id":{"_in":[55,22]}}}), books()).await;
    let results = search(&Client::new(), &server.uri(), "fixture", "Harbour")
        .await
        .unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].external_id, "55");
    assert_eq!(results[0].edition_id.as_deref(), Some("551"));
    assert_eq!(results[1].edition_id.as_deref(), Some("552"));
    assert_eq!(results[1].edition.as_deref(), Some("Paperback · English"));
    assert_eq!(results[1].isbn.as_deref(), Some("9780000000569"));
    assert_eq!(results[2].external_id, "22");
    assert!(results[2].edition_id.is_none());
}

#[tokio::test]
async fn isbn_matches_only_the_exact_edition_without_title_search() {
    let server = MockServer::start().await;
    let filter = json!({"_or":[{"isbn_10":{"_eq":"0000000566"}},{"isbn_13":{"_eq":"0000000566"}}]});
    respond(
        &server,
        json!({"where":{"editions":filter},"edition":filter}),
        books(),
    )
    .await;
    let results = search(&Client::new(), &server.uri(), "fixture", "0-000-00056-6")
        .await
        .unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].edition_id.as_deref(), Some("552"));
}

#[tokio::test]
async fn detail_binds_edition_to_book_and_preserves_edition_page_count() {
    let server = MockServer::start().await;
    let client = Client::new();
    for edition in [552, 553] {
        respond(
            &server,
            json!({"where":{"id":{"_eq":55}},"edition":{"id":{"_eq":edition}}}),
            books(),
        )
        .await;
    }
    let selected = detail(&client, &server.uri(), "fixture", 55, Some(552))
        .await
        .unwrap();
    assert_eq!(selected.pages, Some(352));
    assert_eq!(selected.release_date.as_deref(), Some("2025-03-08"));
    assert_eq!(selected.publisher.as_deref(), Some("Cairn Press"));
    assert_eq!(selected.score, Some(4.28));
    assert_eq!(selected.authors, ["Mira Holt"]);
    assert_eq!(selected.genres, ["Fantasy"]);
    assert_eq!(selected.series.as_deref(), Some("The Tide Atlas"));
    assert_eq!(selected.series_order.as_deref(), Some("1.5"));
    assert!(matches!(
        detail(&client, &server.uri(), "fixture", 55, Some(553)).await,
        Err(Failure::Invalid)
    ));
}
