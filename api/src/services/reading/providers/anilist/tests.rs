use serde_json::Value;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, header, method},
};

use super::*;

async fn exchange(server: &MockServer, variables: Value, data: Value) {
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer synthetic"))
        .and(body_partial_json(json!({"variables": variables})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": data})))
        .expect(1)
        .mount(server)
        .await;
}

async fn viewer() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer synthetic"))
        .and(|req: &wiremock::Request| String::from_utf8_lossy(&req.body).contains("Viewer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":{"Viewer":{"id":7}}})))
        .expect(1)
        .mount(&server)
        .await;
    server
}

fn page(owner: i64, format: &str, media: i64, more: bool) -> Value {
    json!({"Page":{
        "pageInfo":{"hasNextPage":more},
        "mediaList":[{
            "userId":owner, "id":media + 500, "mediaId":media, "status":"CURRENT",
            "progress":10,"progressVolumes":2,
            "media":{"title":{"userPreferred":"Open Sky"},"format":format,"chapters":10,"volumes":null}
        }]
    }})
}

#[tokio::test]
async fn pulls_pages_and_saves_explicit_completion_and_corrections_by_list_entry() {
    let server = viewer().await;
    exchange(
        &server,
        json!({"userId":7,"page":1}),
        page(7, "MANGA", 12, true),
    )
    .await;
    exchange(
        &server,
        json!({"userId":7,"page":2}),
        page(7, "NOVEL", 17, false),
    )
    .await;
    let client = Client::new();
    let url = server.uri();
    let library = pull(&client, &url, "synthetic").await.unwrap();
    assert_eq!(library.account, "7");
    assert_eq!(library.entries.len(), 2);
    let manga = &library.entries[0];
    assert_eq!(manga.media_id, "12");
    assert_eq!(manga.status, "reading");
    assert_eq!(manga.total, Some(10));
    assert_eq!(manga.progress, 10);
    let novel = &library.entries[1];
    assert_eq!(novel.format, "light_novel");
    assert_eq!(novel.progress, 2);
    assert_eq!(novel.total, None);
    let completed = json!({"id":512,"status":"COMPLETED","progress":10});
    exchange(
        &server,
        completed.clone(),
        json!({"SaveMediaListEntry":completed}),
    )
    .await;
    push(&client, &url, "synthetic", manga, "complete", 10)
        .await
        .unwrap();
    let corrected = json!({"id":517,"status":"CURRENT","progressVolumes":1});
    exchange(
        &server,
        corrected.clone(),
        json!({"SaveMediaListEntry":corrected}),
    )
    .await;
    push(&client, &url, "synthetic", novel, "reading", 1)
        .await
        .unwrap();
    let requests = server.received_requests().await.unwrap();
    let updates: Vec<_> = requests
        .iter()
        .map(|request| request.body_json::<Value>().unwrap())
        .filter(|body| {
            body["query"]
                .as_str()
                .unwrap()
                .contains("SaveMediaListEntry")
        })
        .collect();
    assert_eq!(updates[0]["variables"], completed);
    assert_eq!(updates[1]["variables"], corrected);
}

#[tokio::test]
async fn rejects_another_accounts_page() {
    let server = viewer().await;
    exchange(&server, json!({"page":1}), page(8, "MANGA", 12, false)).await;
    assert!(matches!(
        pull(&Client::new(), &server.uri(), "synthetic").await,
        Err(Failure::Invalid)
    ));
}

#[tokio::test]
async fn mismatched_acknowledgment_does_not_confirm_a_write() {
    let server = viewer().await;
    exchange(&server, json!({"page":1}), page(7, "MANGA", 12, false)).await;
    exchange(
        &server,
        json!({"id":512,"progress":4}),
        json!({"SaveMediaListEntry":{"id":512,"status":"CURRENT","progress":3}}),
    )
    .await;
    let client = Client::new();
    let url = server.uri();
    let library = pull(&client, &url, "synthetic").await.unwrap();
    assert!(matches!(
        push(
            &client,
            &url,
            "synthetic",
            &library.entries[0],
            "reading",
            4
        )
        .await,
        Err(Failure::Invalid)
    ));
}

#[tokio::test]
async fn pulls_explicit_remote_completion_without_a_known_total() {
    let server = viewer().await;
    let mut data = page(7, "NOVEL", 17, false);
    data["Page"]["mediaList"][0]["status"] = json!("COMPLETED");
    exchange(&server, json!({"page":1}), data).await;
    let library = pull(&Client::new(), &server.uri(), "synthetic")
        .await
        .unwrap();
    let novel = &library.entries[0];
    assert_eq!(novel.status, "complete");
    assert_eq!(novel.total, None);
    assert_eq!(novel.progress, 2);
}

#[tokio::test]
async fn incomplete_responses_cannot_reset_local_progress() {
    let server = viewer().await;
    let mut data = page(7, "MANGA", 12, false);
    data["Page"]["mediaList"][0]
        .as_object_mut()
        .unwrap()
        .remove("progress");
    exchange(&server, json!({"page":1}), data).await;
    assert!(matches!(
        pull(&Client::new(), &server.uri(), "synthetic").await,
        Err(Failure::Invalid)
    ));
}

#[tokio::test]
async fn an_unsupported_format_does_not_hide_other_entries() {
    let server = viewer().await;
    let mut data = page(7, "UNSUPPORTED", 12, false);
    data["Page"]["mediaList"]
        .as_array_mut()
        .unwrap()
        .push(page(7, "MANGA", 13, false)["Page"]["mediaList"][0].clone());
    exchange(&server, json!({"page":1}), data).await;
    let library = pull(&Client::new(), &server.uri(), "synthetic")
        .await
        .unwrap();
    assert_eq!(library.entries.len(), 1);
    assert_eq!(library.entries[0].media_id, "13");
}

#[tokio::test]
async fn validates_identity_and_excluded_statuses_before_adding_a_novel() {
    let server = MockServer::start().await;
    let url = server.uri();
    let client = Client::new();
    for (id, account, entries) in [
        (50, 7, json!([])),
        (51, 7, json!([{"id":1}])),
        (52, 8, json!([])),
    ] {
        exchange(
            &server,
            json!({"userId":7,"mediaId":id}),
            json!({"Viewer":{"id":account},"Page":{"mediaList":entries}}),
        )
        .await;
    }
    assert!(absent(&client, &url, "synthetic", 7, 50).await.unwrap());
    assert!(!absent(&client, &url, "synthetic", 7, 51).await.unwrap());
    assert_eq!(
        absent(&client, &url, "synthetic", 7, 52).await,
        Err(Failure::Auth)
    );
    let entry = json!({"mediaId":50,"status":"CURRENT","progressVolumes":4});
    exchange(&server, entry.clone(), json!({"SaveMediaListEntry":entry})).await;
    save(
        &client,
        &url,
        "synthetic",
        Target::New(50),
        "volume",
        "reading",
        4,
    )
    .await
    .unwrap();
}
