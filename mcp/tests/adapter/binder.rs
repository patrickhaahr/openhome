use crate::common::{Client, TestApi, binder::yesterday, call_tool, instructions, start_api};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

#[tokio::test]
async fn search_cards_forwards_the_catalogue_search_unchanged() {
    let api = start_api().await;
    let client = api.mcp().await;
    let instructions = instructions(&client);
    assert!(
        instructions.contains("call search_cards")
            && instructions.contains("card_data_unavailable"),
        "{instructions}"
    );
    let direct = |query: &'static str| api.get(format!("/api/binder/cards?card_code={query}"));

    let found = call_tool(&client, "search_cards", json!({"card_code": "OP99-001"})).await;
    assert_eq!(found.is_error, Some(false), "{found:?}");
    let found = found.structured_content.unwrap();
    assert_eq!(
        (
            &found["card_code"],
            &found["cards"][0]["id"],
            &found["cards"][1]["id"],
            &found["cards"][0]["card_value"]
        ),
        (
            &json!("OP99-001"),
            &json!("OP99-001"),
            &json!("OP99-001_p1"),
            &json!({"usd": 2.25, "eur": 2.03, "dkk": 15.18, "observed_on": yesterday(),
                    "rate_date": yesterday(), "stale": false})
        ),
        "{found}"
    );
    assert_eq!(found, direct("OP99-001").await);

    let unlisted = call_tool(&client, "search_cards", json!({"card_code": "OP99-002"})).await;
    assert_eq!(unlisted.is_error, Some(false), "{unlisted:?}");
    assert_eq!(
        unlisted.structured_content.unwrap(),
        json!({"card_code": "OP99-002", "cards": []})
    );

    let malformed = call_tool(&client, "search_cards", json!({"card_code": "OP99"})).await;
    assert_eq!(malformed.is_error, Some(true));
    let malformed = malformed.structured_content.unwrap();
    assert_eq!(malformed["status"], 400);
    assert_eq!(malformed, direct("OP99").await);
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn binder_entry_tools_forward_additions_and_lists_unchanged() {
    let api = start_api().await;
    let direct_get = |query: String| api.get(format!("/api/binder/entries{query}"));
    let owner = api.add_member("Member A").await;
    let client = api.mcp().await;
    call_tool(&client, "search_cards", json!({"card_code": "OP99-001"})).await;
    let request = json!({"card_id": "OP99-001_p1", "quantity": 2, "language": "ja", "request_id": "mcp-binder-1"});
    let clarification = call_tool(&client, "add_binder_entry", request.clone()).await;
    assert_eq!(clarification.is_error, Some(true));
    let clarification = clarification.structured_content.unwrap();
    assert_eq!(clarification["code"], "binder_destination_required");
    assert_eq!(clarification["choices"], json!([owner]));

    let mut request = request;
    request["owner_id"] = owner["id"].clone();
    let added = call_tool(&client, "add_binder_entry", request.clone()).await;
    assert_eq!(added.is_error, Some(false), "{added:?}");
    let added = added.structured_content.unwrap();
    assert_eq!(
        (
            &added["replayed"],
            &added["entry"]["card"]["id"],
            &added["entry"]["language"],
            &added["entry"]["quantity"]
        ),
        (
            &json!(false),
            &json!("OP99-001_p1"),
            &json!("ja"),
            &json!(2)
        ),
        "{added}"
    );

    let replayed = call_tool(&client, "add_binder_entry", request).await;
    assert_eq!(replayed.is_error, Some(false));
    let replayed = replayed.structured_content.unwrap();
    assert_eq!(replayed["replayed"], true);
    assert_eq!(replayed["entry"], added["entry"]);

    let unlisted = call_tool(
        &client,
        "add_binder_entry",
        json!({"owner_id": owner["id"], "card_id": "OP99-002", "request_id": "mcp-binder-2"}),
    )
    .await;
    assert_eq!(unlisted.is_error, Some(true));
    let unlisted = unlisted.structured_content.unwrap();
    assert_eq!(
        (&unlisted["status"], &unlisted["code"]),
        (&json!(404), &json!("card_not_listed"))
    );

    let owner_id = owner["id"].as_str().unwrap();
    for (arguments, query) in [
        (json!({}), String::new()),
        (
            json!({"owner_id": owner_id}),
            format!("?owner_id={owner_id}"),
        ),
        (json!({"owner_id": "nobody"}), "?owner_id=nobody".into()),
    ] {
        let listed = call_tool(&client, "binder_entries", arguments).await;
        assert_eq!(listed.is_error, Some(false), "{listed:?}");
        assert_eq!(listed.structured_content.unwrap(), direct_get(query).await);
    }

    client.cancel().await.unwrap();
}

#[tokio::test]
async fn binder_entries_carry_card_values_and_the_binder_value() {
    let api = start_api().await;
    let owner = api.add_member("Member A").await;
    let owner_id = owner["id"].as_str().unwrap();
    let client = api.mcp().await;
    call_tool(&client, "search_cards", json!({"card_code": "OP99-001"})).await;
    let japanese = call_tool(
        &client,
        "add_binder_entry",
        json!({"owner_id": owner_id, "card_id": "OP99-001_p1", "language": "ja", "request_id": "mcp-binder-1"}),
    )
    .await;
    assert_eq!(japanese.is_error, Some(false), "{japanese:?}");
    let priced = call_tool(
        &client,
        "add_binder_entry",
        json!({"owner_id": owner_id, "card_id": "OP99-001", "quantity": 3, "request_id": "mcp-binder-3"}),
    )
    .await;
    assert_eq!(priced.is_error, Some(false), "{priced:?}");
    let listed = call_tool(&client, "binder_entries", json!({"owner_id": owner_id})).await;
    let listed = listed.structured_content.unwrap();
    assert_eq!(
        listed["binder_values"],
        json!([{"owner_id": owner_id, "usd": 6.75, "eur": 6.09, "dkk": 45.54,
                "unpriced_entries": 1, "oldest_observed_on": yesterday()}]),
        "the Japanese entry is unpriced and the English copies are valued"
    );
    let japanese = &listed["entries"][1];
    assert_eq!(
        (
            &japanese["language"],
            &japanese["card"]["card_value"],
            &japanese["card"]["value_unavailable"]
        ),
        (&json!("ja"), &Value::Null, &json!("japanese_printing"))
    );
    let direct = api
        .get(format!("/api/binder/entries?owner_id={owner_id}"))
        .await;
    assert_eq!(listed, direct);
    client.cancel().await.unwrap();
}

async fn two_entries(api: &TestApi) -> (Client, String, Vec<Value>) {
    let owner_a = api.add_member("Member A").await;
    let owner_a = owner_a["id"].as_str().unwrap().to_owned();
    let client = api.mcp().await;
    let mut entries = vec![];
    for (language, request_id) in [("en", "mcp-edit-1"), ("ja", "mcp-edit-2")] {
        let added = call_tool(
            &client,
            "add_binder_entry",
            json!({"owner_id": owner_a, "card_id": "OP99-001", "language": language,
                   "quantity": 2, "note": "sleeved", "request_id": request_id}),
        )
        .await;
        assert_eq!(added.is_error, Some(false), "{added:?}");
        entries.push(added.structured_content.unwrap()["entry"]["id"].clone());
    }
    (client, owner_a, entries)
}

#[tokio::test]
async fn update_binder_entry_forwards_the_request_unchanged() {
    let api = start_api().await;
    let (client, owner_a, entries) = two_entries(&api).await;
    let uri = |entry: &Value| {
        format!(
            "/api/household-users/{owner_a}/binder/entries/{}",
            entry.as_str().unwrap()
        )
    };
    let direct_patch =
        |entry: &Value, body| api.request(reqwest::Method::PATCH, uri(entry), Some(body));

    for patch in [
        json!({"quantity": 5}),
        json!({"note": null}),
        json!({"note": "binder 2", "quantity": 1}),
    ] {
        let mut arguments = patch.clone();
        arguments["owner_id"] = json!(owner_a);
        arguments["entry_id"] = entries[0].clone();
        let updated = call_tool(&client, "update_binder_entry", arguments).await;
        assert_eq!(updated.is_error, Some(false), "{updated:?}");
        assert_eq!(
            updated.structured_content.unwrap(),
            direct_patch(&entries[0], patch).await
        );
    }
    let read_back = call_tool(&client, "binder_entries", json!({"owner_id": owner_a})).await;
    let read_back = read_back.structured_content.unwrap();
    assert_eq!(
        (
            &read_back["entries"][0]["quantity"],
            &read_back["entries"][0]["note"],
        ),
        (&json!(1), &json!("binder 2"))
    );

    let collision = json!({"owner_id": owner_a, "entry_id": entries[0], "language": "ja"});
    let conflict = call_tool(&client, "update_binder_entry", collision).await;
    assert_eq!(conflict.is_error, Some(true));
    let conflict = conflict.structured_content.unwrap();
    assert_eq!(conflict["status"], 409);
    assert_eq!(
        conflict,
        direct_patch(&entries[0], json!({"language": "ja"})).await
    );
    let invalid = call_tool(
        &client,
        "update_binder_entry",
        json!({"owner_id": owner_a, "entry_id": entries[0], "quantity": 0}),
    )
    .await;
    assert_eq!(invalid.is_error, Some(true));
    assert_eq!(invalid.structured_content.unwrap()["status"], 400);
    let wrong_owner = call_tool(
        &client,
        "update_binder_entry",
        json!({"owner_id": "nobody", "entry_id": entries[0], "quantity": 2}),
    )
    .await;
    assert_eq!(wrong_owner.is_error, Some(true));
    assert_eq!(wrong_owner.structured_content.unwrap()["status"], 404);
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn delete_binder_entry_forwards_the_request_unchanged() {
    let api = start_api().await;
    let (client, owner_a, entries) = two_entries(&api).await;
    let target = json!({"owner_id": owner_a, "entry_id": entries[0]});
    let wrong = json!({"owner_id": "nobody", "entry_id": entries[0]});
    assert_eq!(
        call_tool(&client, "delete_binder_entry", wrong)
            .await
            .is_error,
        Some(true)
    );
    assert_eq!(
        call_tool(&client, "delete_binder_entry", target.clone())
            .await
            .structured_content,
        Some(json!({"deleted": true}))
    );
    let repeated = call_tool(&client, "delete_binder_entry", target).await;
    assert_eq!(repeated.is_error, Some(true));
    assert_eq!(repeated.structured_content.unwrap()["status"], 404);
    let left = call_tool(&client, "binder_entries", json!({"owner_id": owner_a})).await;
    let left = left.structured_content.unwrap();
    assert_eq!(left["entries"].as_array().unwrap().len(), 1);
    assert_eq!(left["entries"][0]["id"], entries[1]);
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn global_instructions_describe_the_binder_photo_workflow() {
    let api = start_api().await;
    let client = api.mcp().await;
    let instructions = instructions(&client);
    assert!(
        instructions.contains("add_binder_entry")
            && instructions.contains("binder_destination_required")
            && instructions.contains("Never store the user's photo")
            && instructions.contains("in DKK unless the user asks for EUR or USD"),
        "{instructions}"
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn card_prices_forwards_the_price_history_unchanged() {
    let api = start_api().await;
    let client = api.mcp().await;
    call_tool(&client, "search_cards", json!({"card_code": "OP99-001"})).await;
    let direct =
        |query: &'static str| api.get(format!("/api/binder/cards/OP99-001_p1/prices{query}"));

    let history = call_tool(&client, "card_prices", json!({"card_id": "OP99-001_p1"})).await;
    assert_eq!(history.is_error, Some(false), "{history:?}");
    let history = history.structured_content.unwrap();
    assert_eq!(
        history,
        json!({"card_id": "OP99-001_p1", "prices": [{
            "observed_on": yesterday(), "usd": 2.25, "eur": 2.03, "dkk": 15.18,
            "rate_date": yesterday()
        }]})
    );
    assert_eq!(history, direct("").await);

    let from = yesterday().next().to_string();
    let empty = call_tool(
        &client,
        "card_prices",
        json!({"card_id": "OP99-001_p1", "from": from}),
    )
    .await;
    assert_eq!(empty.is_error, Some(false), "{empty:?}");
    assert_eq!(
        empty.structured_content.unwrap(),
        json!({"card_id": "OP99-001_p1", "prices": []})
    );

    let malformed = call_tool(
        &client,
        "card_prices",
        json!({"card_id": "OP99-001_p1", "to": "soon"}),
    )
    .await;
    assert_eq!(malformed.is_error, Some(true));
    let malformed = malformed.structured_content.unwrap();
    assert_eq!(malformed["status"], 400);
    assert_eq!(malformed, direct("?to=soon").await);

    let unknown = call_tool(&client, "card_prices", json!({"card_id": "OP99-404"})).await;
    assert_eq!(unknown.is_error, Some(true));
    assert_eq!(unknown.structured_content.unwrap()["status"], 404);
    client.cancel().await.unwrap();
}
