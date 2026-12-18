use crate::common::{
    API_KEY, Client, call_tool, connect, instructions, serve, start_api, start_api_with_catalog,
    start_mcp,
};
use axum::{
    Json, Router,
    extract::Query,
    routing::{get, post},
};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use std::collections::HashMap;

async fn success(client: &Client, tool: &'static str, args: Value) -> Value {
    let result = call_tool(client, tool, args).await;
    assert_eq!(result.is_error, Some(false), "{tool}: {result:?}");
    let body = result.structured_content.unwrap();
    let text = &result.content[0].as_text().unwrap().text;
    assert_eq!(serde_json::from_str::<Value>(text).unwrap(), body, "{tool}");
    body
}

#[tokio::test]
async fn reading_order_survives_reopen_and_progress_is_owner_scoped() {
    let api = start_api().await;
    let owner = api.add_member("Member A").await;
    let other = api.add_member("Member B").await;
    let client = api.mcp().await;
    let reader = json!({"owner_id":owner["id"]});
    let list = success(
        &client,
        "create_reading_list",
        json!({"owner_id":owner["id"], "name":"Road to Secret Wars", "request_id":"reading-list"}),
    )
    .await;
    let list_id = &list["list"]["id"];
    let comic = json!({
        "owner_id":owner["id"], "title":"Avengers", "year":2012, "issue":"40", "total":1,
        "format":"comic", "unit":"issue", "list_id":list_id, "request_id":"reading-avengers"
    });
    let first = success(&client, "add_reading_entry", comic.clone()).await;
    assert_eq!(
        success(&client, "add_reading_entry", comic).await["replayed"],
        true
    );
    let next = success(
        &client,
        "add_reading_entry",
        json!({
            "owner_id":owner["id"], "title":"New Avengers", "year":2013, "issue":"29",
            "format":"comic", "unit":"issue", "request_id":"reading-new-avengers"
        }),
    )
    .await;
    let first_id = &first["entry"]["id"];
    let next_id = &next["entry"]["id"];
    let order = success(
        &client,
        "set_reading_order",
        json!({"owner_id":owner["id"], "list_id":list_id, "expected_entry_ids":[first_id],"entry_ids":[first_id, next_id]}),
    )
    .await;
    assert_eq!(order["next_id"], *first_id);
    let complete = json!({
        "owner_id":owner["id"], "entry_id":first_id, "revision":first["entry"]["revision"],
        "status":"complete", "progress":1
    });
    let mut wrong_owner = complete.clone();
    wrong_owner["owner_id"] = other["id"].clone();
    assert_eq!(
        call_tool(&client, "update_reading_progress", wrong_owner)
            .await
            .is_error,
        Some(true)
    );
    let updated = success(&client, "update_reading_progress", complete.clone()).await;
    assert_eq!(updated["status"], "complete");
    assert_eq!(updated["total"], 1);
    let stale = call_tool(&client, "update_reading_progress", complete).await;
    assert_eq!(stale.structured_content.unwrap()["status"], 409);
    client.cancel().await.unwrap();

    let client = api.mcp().await;
    let next_up = success(
        &client,
        "reading_library",
        json!({"owner_id":owner["id"], "next_up":true}),
    )
    .await;
    assert_eq!(next_up["entries"], json!([next["entry"]]));
    assert_eq!(next_up["lists"][0]["entry_ids"], json!([first_id, next_id]));
    let library = success(&client, "reading_library", reader).await;
    assert_eq!(library["lists"][0]["next_id"], *next_id);
    let path = format!(
        "/api/household-users/{}/reading",
        owner["id"].as_str().unwrap()
    );
    assert_eq!(library, api.get(path).await);
    assert_eq!(
        success(&client, "reading_library", json!({"owner_id":other["id"]})).await,
        json!({"entries":[], "lists":[]})
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn goodreads_reimport_preserves_updated_progress_and_unknown_total() {
    let api = start_api().await;
    let owner = api.add_member("Member A").await;
    let client = api.mcp().await;
    let csv = "Book Id,Title,Author,Number of Pages,Exclusive Shelf\n42,Quiet Orbit,A. Writer,200,to-read\n";
    let import = json!({"owner_id":owner["id"], "csv":csv});
    let reader = json!({"owner_id":owner["id"]});
    assert_eq!(
        success(&client, "import_goodreads", import.clone()).await["added"],
        1
    );
    let library = success(&client, "reading_library", reader.clone()).await;
    let book = &library["entries"][0];
    let updated = success(
        &client,
        "update_reading_progress",
        json!({
            "owner_id":owner["id"], "entry_id":book["id"], "revision":book["revision"],
            "status":"reading", "progress":16, "total":null
        }),
    )
    .await;
    assert_eq!(updated["progress"], 16);
    assert_eq!(updated["total"], Value::Null);
    assert_eq!(
        success(&client, "import_goodreads", import).await["skipped"],
        1
    );
    assert_eq!(
        success(&client, "reading_library", reader.clone()).await["entries"],
        json!([updated])
    );
    let connections = success(&client, "reading_connections", reader).await;
    let direct = api
        .get(format!(
            "/api/household-users/{}/reading/connections",
            owner["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(connections, json!({"items":direct}));
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn metron_queries_keep_series_names_in_one_parameter() {
    let api = Router::new().route(
        "/api/household-users/member/reading/metron",
        get(|Query(query): Query<HashMap<String, String>>| async move { Json(query) }),
    );
    let api_url = format!("http://{}", serve(api).await);
    let client = connect(&start_mcp(&api_url, API_KEY).await, API_KEY)
        .await
        .unwrap();
    let result = success(
        &client,
        "search_metron",
        json!({"owner_id":"member","query":"Fire & Ice #1"}),
    )
    .await;
    assert_eq!(result, json!({"q":"Fire & Ice #1"}));
    client.cancel().await.unwrap();
}

fn hardcover() -> Router {
    Router::new().route(
        "/hardcover",
        post(|Json(request): Json<Value>| async move {
            if let Some(q) = request["variables"]["q"].as_str() {
                assert_eq!(q, "Stars & Water");
                return Json(json!({"data":{"search":{"ids":[55]}}}));
            }
            Json(json!({"data":{"books":[{
                "id":55, "title":"Stars & Water",
                "contributions":[{"author":{"name":"Mira Holt"}}],
                "editions":[
                    {"id":551, "pages":320, "edition_format":"Hardcover"},
                    {"id":552, "pages":352, "edition_format":"Paperback", "isbn_13":"9780000000569"}
                ]
            }]}}))
        }),
    )
}

#[tokio::test]
async fn choose_an_edition_apply_once_correct_and_finish_through_mcp() {
    let api = start_api_with_catalog(hardcover()).await;
    let owner = api.add_member("Alex").await;
    let id = &owner["id"];
    let client = api.mcp().await;
    assert!(instructions(&client).contains("apply_reading_result"));
    let search = success(
        &client,
        "search_reading_catalog",
        json!({"owner_id":id,"provider":"hardcover","query":"Stars & Water"}),
    )
    .await;
    let results = search["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["external_id"], results[1]["external_id"]);
    assert_ne!(results[0]["edition_id"], results[1]["edition_id"]);
    let choice = &results[1];
    let mut args = json!({
        "owner_id":id,"provider":choice["provider"],"external_id":choice["external_id"],
        "edition_id":choice["edition_id"]
    });
    let details = success(&client, "reading_catalog_details", args.clone()).await;
    assert_eq!(details["isbn"], "9780000000569");
    assert_eq!(details["pages"], 352);
    args["request_id"] = json!("edition-add");
    args["status"] = json!("reading");
    args["progress"] = json!(7);
    let first = success(&client, "apply_reading_result", args.clone()).await;
    assert_eq!(first["entry"]["metadata"]["edition_id"], "552");
    assert_eq!(first["entry"]["progress"], 7);
    assert_eq!(
        success(&client, "apply_reading_result", args.clone()).await["replayed"],
        true
    );
    let current = success(
        &client,
        "reading_library",
        json!({"owner_id":id, "query":"holt", "status":"reading"}),
    )
    .await;
    assert_eq!(current["entries"], json!([first["entry"]]));
    let entry = &current["entries"][0];
    args["request_id"] = json!("edition-correct");
    args["entry_id"] = entry["id"].clone();
    args["revision"] = entry["revision"].clone();
    args["progress"] = json!(6);
    let corrected = success(&client, "apply_reading_result", args).await;
    assert_eq!(corrected["entry"]["id"], entry["id"]);
    assert_eq!(corrected["entry"]["progress"], 6);
    let updated = success(
        &client,
        "set_reading_metadata",
        json!({"owner_id":id, "entry_id":entry["id"],"revision":corrected["entry"]["revision"],
            "overrides":{"title":"Starfall"}}),
    )
    .await;
    assert_eq!(updated["metadata"]["title"], "Starfall");
    let finished = success(
        &client,
        "update_reading_progress",
        json!({"owner_id":id,"entry_id":entry["id"],"revision":updated["revision"],
               "status":"complete","progress":352}),
    )
    .await;
    assert_eq!(finished["status"], "complete");
    let saved = success(&client, "reading_library", json!({"owner_id":id})).await;
    assert_eq!(saved["entries"], json!([finished]));
    assert_eq!(
        saved,
        api.get(format!(
            "/api/household-users/{}/reading",
            id.as_str().unwrap()
        ))
        .await
    );
    let reading = success(
        &client,
        "reading_library",
        json!({"owner_id":id, "status":"reading","entry_id":entry["id"]}),
    )
    .await;
    assert_eq!(reading["entries"], json!([]));
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn unavailable_catalog_explains_the_gate_and_leaves_library_empty() {
    let api = start_api().await;
    let owner = api.add_member("Alex").await;
    let client = api.mcp().await;
    for (provider, reason) in [("anilist", "approval"), ("hardcover", "token")] {
        let response = call_tool(
            &client,
            "search_reading_catalog",
            json!({"owner_id":owner["id"], "provider":provider, "query":"Orbit"}),
        )
        .await;
        assert_eq!(response.is_error, Some(true));
        let body = response.structured_content.unwrap();
        assert_eq!(body["status"], 503);
        assert!(body["error"].as_str().unwrap().contains(reason));
        let text = &response.content[0].as_text().unwrap().text;
        assert_eq!(serde_json::from_str::<Value>(text).unwrap(), body);
    }
    let library = success(&client, "reading_library", json!({"owner_id":owner["id"]})).await;
    assert_eq!(library["entries"], json!([]));
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn chapter_marks_preserve_gaps_and_pages_across_retries_undo_and_reopen() {
    let api = start_api().await;
    let owner = api.add_member("Reader").await;
    let other = api.add_member("Other").await;
    let client = api.mcp().await;
    let added = success(
        &client,
        "add_reading_entry",
        json!({
            "owner_id": owner["id"], "title":"Finite Groups", "format":"book",
            "unit":"page", "progress":82, "total":300, "status":"reading",
            "request_id":"chapter-test"
        }),
    )
    .await;
    let entry = &added["entry"];
    let reader = json!({"owner_id":owner["id"],"entry_id":entry["id"]});
    let read = "reading_chapters";
    let set = "set_reading_chapter";
    let start = success(&client, read, reader.clone()).await;
    assert_eq!(start["total"], Value::Null);
    let mark = |chapter: i32, completed: bool, current: &Value| {
        json!({
            "owner_id":owner["id"], "entry_id":entry["id"],
            "chapter":chapter, "completed":completed, "revision":current["revision"]
        })
    };
    let first = success(&client, set, mark(1, true, &start)).await;
    let third = mark(3, true, &first);
    let sparse = success(&client, set, third.clone()).await;
    assert_eq!(success(&client, set, third.clone()).await, sparse);
    assert_eq!(sparse["completed"], json!([1, 3]));
    assert_eq!(sparse["completed_count"], 2);
    assert_eq!(sparse["next_chapter"], 2);
    for (tool, mut args) in [(read, reader.clone()), (set, mark(2, true, &sparse))] {
        args["owner_id"] = other["id"].clone();
        let denied = call_tool(&client, tool, args).await;
        assert_eq!(denied.structured_content.unwrap()["status"], 404);
    }
    let undo = mark(3, false, &sparse);
    let one = success(&client, set, undo.clone()).await;
    assert_eq!(one["completed"], json!([1]));
    assert_eq!(success(&client, set, undo).await, one);
    let stale = call_tool(&client, set, third).await;
    assert_eq!(stale.structured_content.unwrap()["status"], 409);
    client.cancel().await.unwrap();

    let client = api.mcp().await;
    assert_eq!(success(&client, read, reader.clone()).await, one);
    let library = success(&client, "reading_library", reader).await;
    assert_eq!(&library["entries"][0], entry);
    client.cancel().await.unwrap();
}
