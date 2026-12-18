use crate::common::{API_KEY, call_tool, connect, start_api, start_mcp};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

#[tokio::test]
async fn manual_watchlist_tools_forward_owner_targeted_plans_and_api_receipts_unchanged() {
    let api = start_api().await;
    let mut owners = Vec::new();
    for name in ["Member A", "Member B"] {
        let owner = api.add_member(name).await;
        owners.push(owner);
    }
    let mcp = start_mcp(&api.url, API_KEY).await;
    assert!(connect(&mcp, "wrong-key").await.is_err());
    let client = connect(&mcp, API_KEY).await.unwrap();
    assert_eq!(
        call_tool(&client, "household_users", json!({}))
            .await
            .structured_content,
        Some(json!({"items": owners}))
    );
    let payload = json!({"kind":"series","title":"A Quiet Orbit","request_id":"mcp-watch-1"});
    let clarification = call_tool(&client, "add_watchlist_entry", payload.clone()).await;
    let direct = api
        .request(
            reqwest::Method::POST,
            "/api/watchlist/entries",
            Some(payload.clone()),
        )
        .await;
    assert_eq!(clarification.is_error, Some(true));
    assert_eq!(direct["code"], "watchlist_destination_required");
    assert_eq!(clarification.structured_content, Some(direct));
    let mut payload = payload;
    payload["owner_id"] = owners[0]["id"].clone();
    let added = call_tool(&client, "add_watchlist_entry", payload.clone()).await;
    assert_eq!(added.is_error, Some(false));
    let addition = added.structured_content.unwrap();
    assert_eq!(addition["entry"]["status"], "planned");
    assert_eq!(addition["entry"]["kind"], "series");
    let replayed = call_tool(&client, "add_watchlist_entry", payload.clone()).await;
    assert_eq!(
        replayed.structured_content,
        Some(json!({"entry":addition["entry"],"replayed":true}))
    );
    let mut changed = payload.clone();
    changed["owner_id"] = owners[1]["id"].clone();
    assert_eq!(
        call_tool(&client, "add_watchlist_entry", changed)
            .await
            .is_error,
        Some(true)
    );
    let listed = call_tool(&client, "watchlist_entries", json!({})).await;
    let direct = api.get("/api/watchlist/entries").await;
    assert_eq!(listed.structured_content, Some(json!({"items": direct})));
    let target = json!({"owner_id":owners[0]["id"],"entry_id":addition["entry"]["id"]});
    assert_eq!(
        call_tool(&client, "watchlist_entry", target.clone())
            .await
            .structured_content,
        Some(addition["entry"].clone())
    );
    let wrong = json!({"owner_id":owners[1]["id"],"entry_id":addition["entry"]["id"]});
    assert_eq!(
        call_tool(&client, "delete_watchlist_entry", wrong)
            .await
            .is_error,
        Some(true)
    );
    assert_eq!(
        call_tool(&client, "delete_watchlist_entry", target.clone())
            .await
            .structured_content,
        Some(json!({"deleted":true}))
    );
    assert_eq!(
        call_tool(&client, "watchlist_entry", target.clone())
            .await
            .is_error,
        Some(true)
    );
    assert_eq!(
        call_tool(&client, "delete_watchlist_entry", target)
            .await
            .is_error,
        Some(true)
    );
    assert_eq!(
        call_tool(&client, "add_watchlist_entry", payload)
            .await
            .is_error,
        Some(true)
    );
    assert_eq!(
        call_tool(&client, "watchlist_entries", json!({}))
            .await
            .structured_content,
        Some(json!({"items": []}))
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn watchlist_corrections_and_filters_forward_to_real_axum_with_omission_and_null_preserved() {
    let api = start_api().await;
    let owner = api.add_member("Member A").await;
    let client = api.mcp().await;
    let added = call_tool(&client, "add_watchlist_entry", json!({"owner_id":owner["id"],"kind":"series","title":"A Quiet Orbit","request_id":"correct-watch"})).await.structured_content.unwrap();
    let target = json!({"owner_id":owner["id"],"entry_id":added["entry"]["id"]});
    let path = format!(
        "/api/household-users/{}/watchlist/entries/{}",
        owner["id"].as_str().unwrap(),
        added["entry"]["id"].as_str().unwrap()
    );
    for patch in [
        json!({"status":"watching"}),
        json!({"status":"completed","date_added":"2024-02-28","completion_date":"2024-02-29"}),
        json!({"date_added":"2024-02-27"}),
        json!({"status":"completed"}),
        json!({"status":"planned","completion_date":null}),
    ] {
        let mut args = target.clone();
        args.as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        let result = call_tool(&client, "update_watchlist_entry", args).await;
        assert_eq!(result.is_error, Some(false), "{result:?}");
        let stored = api.get(&path).await;
        assert_eq!(result.structured_content, Some(stored.clone()));
        assert_eq!(stored["kind"], "series");
        if patch.get("completion_date").is_none() && patch["status"] != "watching" {
            assert_eq!(stored["completion_date"], "2024-02-29");
        }
    }
    let filtered = call_tool(
        &client,
        "watchlist_entries",
        json!({"owner_id":owner["id"],"status":"planned"}),
    )
    .await;
    let direct = api
        .get(format!(
            "/api/watchlist/entries?owner_id={}&status=planned",
            owner["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(filtered.structured_content, Some(json!({"items": direct})));
    assert_eq!(
        call_tool(&client, "watchlist_entries", json!({"status":"completed"}))
            .await
            .structured_content,
        Some(json!({"items": []}))
    );
    assert_eq!(
        call_tool(
            &client,
            "watchlist_entries",
            json!({"owner_id":"missing&status=planned"})
        )
        .await
        .structured_content,
        Some(json!({"items": []}))
    );
    for patch in [
        json!({"completion_date":"2024-02-29"}),
        json!({"date_added":null}),
        json!({"status":"completed","completion_date":null}),
        json!({"date_added":"2024-02-30"}),
    ] {
        let mut args = target.clone();
        args.as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        let forwarded = call_tool(&client, "update_watchlist_entry", args).await;
        let direct = api
            .request(reqwest::Method::PATCH, &path, Some(patch.clone()))
            .await;
        assert_eq!(forwarded.is_error, Some(true));
        assert_eq!(forwarded.structured_content, Some(direct));
    }
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn watchlist_write_auth_and_transport_failures_remain_tool_errors() {
    let api = start_api().await;
    for (api_url, key, expected_status) in [
        (api.url.as_str(), "wrong-key", json!(401)),
        ("http://127.0.0.1:1", API_KEY, Value::Null),
    ] {
        let client = connect(&start_mcp(api_url, key).await, API_KEY)
            .await
            .unwrap();
        for (tool, args) in [
            (
                "add_watchlist_entry",
                json!({"owner_id":"synthetic-owner","kind":"movie","title":"A Quiet Orbit","request_id":"failed-watch"}),
            ),
            (
                "update_watchlist_entry",
                json!({"owner_id":"synthetic-owner","entry_id":"synthetic-entry","status":"completed"}),
            ),
        ] {
            let result = call_tool(&client, tool, args).await;
            assert_eq!(result.is_error, Some(true));
            assert_eq!(
                result.structured_content.unwrap()["status"],
                expected_status
            );
        }
        client.cancel().await.unwrap();
    }
}

async fn confirmed(client: &crate::common::Client, tool: &'static str, args: Value) -> Value {
    let result = call_tool(client, tool, args).await;
    assert_eq!(result.is_error, Some(false), "{tool}: {result:?}");
    let payload = result.structured_content.unwrap();
    let text = &result.content[0].as_text().unwrap().text;
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        payload,
        "{tool}"
    );
    payload
}

#[tokio::test]
async fn individual_episode_watches_are_owner_scoped_and_do_not_imply_previous_episodes() {
    let api = start_api().await;
    let owner = api.add_member("Viewer").await;
    let other = api.add_member("Other").await;
    let client = api.mcp().await;
    let viewer = json!({"owner_id": owner["id"]});
    let status = confirmed(&client, "watchlist_sync", viewer.clone()).await;
    assert_eq!(status, json!({"state":"disconnected","last_success":null}));
    let added = confirmed(&client, "add_watchlist_entry",
        json!({"owner_id":owner["id"],"kind":"series","title":"Orbit","request_id":"explicit-episode"})).await;
    let entry = &added["entry"]["id"];
    let mut watch = json!({"owner_id":other["id"],"entry_id":entry,"season":2,"episode":5});
    assert_eq!(
        call_tool(&client, "record_watchlist_episode", watch.clone())
            .await
            .is_error,
        Some(true)
    );
    watch["owner_id"] = owner["id"].clone();
    let recorded = confirmed(&client, "record_watchlist_episode", watch.clone()).await;
    assert_eq!(
        confirmed(&client, "record_watchlist_episode", watch).await,
        recorded
    );
    assert_eq!(recorded["episodes"], json!([{"season":2,"episode":5}]));
    assert_eq!(
        confirmed(&client, "watchlist_tracking", viewer.clone()).await["items"],
        json!([recorded])
    );
    let target = json!({"owner_id":owner["id"],"entry_id":entry});
    assert_eq!(
        confirmed(&client, "watchlist_entry", target).await["status"],
        "watching"
    );
    confirmed(
        &client,
        "update_watchlist_entry",
        json!({"owner_id":owner["id"],"entry_id":entry,"status":"completed"}),
    )
    .await;
    assert_eq!(
        confirmed(&client, "watchlist_tracking", viewer).await["items"],
        json!([recorded])
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn imdb_preview_applies_once_and_manual_plans_can_receive_a_selected_match() {
    let api = crate::common::start_api_with_tmdb().await;
    let owner = api.add_member("Viewer").await;
    let other = api.add_member("Other").await;
    let client = api.mcp().await;
    let mut request = json!({"owner_id":owner["id"],"csv":"Const,Title,Title Type\ntt1234567,Orbit,Movie\n","apply":false});
    let preview = confirmed(&client, "import_imdb_watchlist", request.clone()).await;
    assert_eq!(preview["rows"][0]["state"], "ready");
    assert_eq!(preview["added"], 0);
    request["apply"] = json!(true);
    assert_eq!(
        confirmed(&client, "import_imdb_watchlist", request.clone()).await["added"],
        1
    );
    assert_eq!(
        confirmed(&client, "import_imdb_watchlist", request).await["added"],
        0
    );
    let planned = confirmed(
        &client,
        "add_watchlist_entry",
        json!({"owner_id":other["id"],"title":"Orbit","kind":"movie","request_id":"manual-link"}),
    )
    .await;
    let found = confirmed(
        &client,
        "search_watchlist_titles",
        json!({"query":"Orbit","kind":"movie"}),
    )
    .await;
    let linked = confirmed(&client,"link_watchlist_title",json!({"owner_id":other["id"],"entry_id":planned["entry"]["id"],"tmdb_id":found["items"][0]["tmdb_id"]})).await;
    assert_eq!(linked["id"], planned["entry"]["id"]);
    assert_eq!(linked["tmdb_id"], preview["rows"][0]["tmdb_id"]);
    assert_eq!(linked["title"], "A Quiet Orbit");
    assert_eq!(linked["status"], "planned");
    client.cancel().await.unwrap();
}
