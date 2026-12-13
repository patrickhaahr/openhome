use crate::common::{call_tool, food_database, instructions, start_api, start_api_with_foods};
use base64::Engine;
use openhome_api::services::nutrition::meal_photos::MAX_PHOTO_BYTES;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "one real MCP workflow owns logging, receipt replay, day reads, correction and deletion"
)]
async fn meal_log_tools_forward_logs_receipts_days_and_errors_unchanged() {
    let api = start_api().await;
    let client = api.mcp().await;
    let instructions = instructions(&client);
    assert!(
        instructions.contains("explicit eaten_at")
            && instructions.contains("Split a mixed dish")
            && instructions.contains("reuse the identical arguments and request_id"),
        "{instructions}"
    );

    let payload = json!({
        "eaten_at": "2026-10-29T08:15:00+01:00",
        "note": "after the run",
        "portions": [{"food_id": 1693, "grams": 150}],
        "request_id": "mcp-meal-1",
    });
    let logged = call_tool(&client, "log_meal", payload.clone()).await;
    assert_eq!(logged.is_error, Some(false), "{logged:?}");
    let logged = logged.structured_content.unwrap();
    assert_eq!(logged["replayed"], false);
    let meal_log = logged["meal_log"].clone();
    assert_eq!(meal_log["day"], "2026-10-29");
    assert_eq!(
        meal_log["portions"][0]["nutrients"]["energy_kcal"],
        json!({"value": 93.0, "unit": "kcal", "source": "food"})
    );
    assert_eq!(
        call_tool(&client, "log_meal", payload.clone())
            .await
            .structured_content,
        Some(json!({"meal_log": meal_log, "replayed": true}))
    );
    let mut changed = payload.clone();
    changed["portions"][0]["grams"] = json!(200);
    let conflict = call_tool(&client, "log_meal", changed).await;
    assert_eq!(conflict.is_error, Some(true));
    assert_eq!(conflict.structured_content.unwrap()["status"], 409);

    let day = call_tool(&client, "meal_logs", json!({"day": "2026-10-29"})).await;
    let expected = api.get("/api/nutrition/meal-logs?day=2026-10-29").await;
    assert_eq!(expected["meal_logs"], json!([meal_log]));
    assert_eq!(day.structured_content, Some(expected));
    let range = call_tool(
        &client,
        "meal_logs",
        json!({"from": "2026-10-28", "to": "2026-10-29"}),
    )
    .await;
    assert_eq!(
        range.structured_content,
        Some(
            api.get("/api/nutrition/meal-logs?from=2026-10-28&to=2026-10-29")
                .await
        )
    );
    let nutrition_day = call_tool(&client, "nutrition_day", json!({"day": "2026-10-29"})).await;
    let expected = api.get("/api/nutrition/days/2026-10-29").await;
    assert_eq!(
        expected["totals"]["protein"],
        json!({
            "value": 16.5, "unit": "g", "unknown_portions": 0,
            "food": 16.5, "supplements": null,
        })
    );
    assert_eq!(nutrition_day.structured_content, Some(expected));

    let id = meal_log["id"].as_str().unwrap();
    let updated = call_tool(
        &client,
        "update_meal_log",
        json!({"meal_log_id": id, "eaten_at": "2026-10-28T21:00:00+01:00", "note": null}),
    )
    .await
    .structured_content
    .unwrap();
    assert_eq!(
        (&updated["day"], &updated["note"], &updated["portions"]),
        (&json!("2026-10-28"), &Value::Null, &meal_log["portions"])
    );
    let null_portions = call_tool(
        &client,
        "update_meal_log",
        json!({"meal_log_id": id, "portions": null}),
    )
    .await;
    assert_eq!(null_portions.is_error, Some(true));

    let target = json!({"meal_log_id": id});
    assert_eq!(
        call_tool(&client, "delete_meal_log", target.clone())
            .await
            .structured_content,
        Some(json!({"deleted": true}))
    );
    for (tool, arguments) in [
        ("delete_meal_log", target.clone()),
        (
            "update_meal_log",
            json!({"meal_log_id": id, "note": "late"}),
        ),
        ("log_meal", payload),
    ] {
        assert_eq!(
            call_tool(&client, tool, arguments).await.is_error,
            Some(true),
            "{tool}"
        );
    }
    for (tool, arguments, path) in [
        (
            "meal_logs",
            json!({"day": "2026-02-30"}),
            "/api/nutrition/meal-logs?day=2026-02-30",
        ),
        (
            "nutrition_day",
            json!({"day": "yesterday"}),
            "/api/nutrition/days/yesterday",
        ),
    ] {
        let result = call_tool(&client, tool, arguments).await;
        assert_eq!(result.is_error, Some(true), "{tool}");
        assert_eq!(
            result.structured_content,
            Some(api.get(path).await),
            "{tool}"
        );
    }

    let importing = start_api_with_foods(food_database(false).await).await;
    let client = importing.mcp().await;
    for (tool, arguments) in [
        (
            "log_meal",
            json!({
                "eaten_at": "2026-10-29T08:15:00+01:00",
                "portions": [{"food_id": 1693, "grams": 150}],
                "request_id": "mcp-meal-2",
            }),
        ),
        ("nutrition_day", json!({"day": "2026-10-29"})),
    ] {
        let result = call_tool(&client, tool, arguments).await;
        assert_eq!(result.is_error, Some(true), "{tool}");
        let error = result.structured_content.unwrap();
        assert_eq!(
            (&error["code"], &error["state"], &error["status"]),
            (
                &json!("food_database_unavailable"),
                &json!("importing"),
                &json!(503)
            ),
            "{tool}: {error}"
        );
    }
    client.cancel().await.unwrap();
}

const PIXEL_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

#[tokio::test]
async fn meal_log_photos_forward_unchanged_including_a_full_size_payload() {
    let api = start_api().await;
    let client = api.mcp().await;
    let instructions = instructions(&client);
    assert!(
        instructions.contains("pass the image file as base64 in photo"),
        "{instructions}"
    );
    let day =
        || async { api.get("/api/nutrition/meal-logs?day=2026-10-29").await["meal_logs"].clone() };
    let meal = |request_id: &str, photo: &str| {
        json!({
            "eaten_at": "2026-10-29T08:15:00+01:00",
            "portions": [{"food_id": 1693, "grams": 150}],
            "request_id": request_id,
            "photo": photo,
        })
    };

    let logged = call_tool(&client, "log_meal", meal("mcp-photo-1", PIXEL_PNG)).await;
    assert_eq!(logged.is_error, Some(false), "{logged:?}");
    let meal_log = logged.structured_content.unwrap()["meal_log"].clone();
    let photo = meal_log["photo"].clone();
    assert_eq!(
        (
            &photo["width"],
            &photo["height"],
            &photo["thumbnail"]["width"]
        ),
        (&json!(1), &json!(1), &json!(1))
    );
    assert_eq!(day().await, json!([meal_log]));

    let id = meal_log["id"].as_str().unwrap();
    let replaced = call_tool(
        &client,
        "update_meal_log",
        json!({"meal_log_id": id, "photo": PIXEL_PNG}),
    )
    .await
    .structured_content
    .unwrap();
    assert_ne!(replaced["photo"]["id"], photo["id"]);
    let removed = call_tool(
        &client,
        "update_meal_log",
        json!({"meal_log_id": id, "photo": null}),
    )
    .await
    .structured_content
    .unwrap();
    assert_eq!(removed["photo"], Value::Null);
    assert_eq!(day().await, json!([removed]));

    let jpeg_signature = [0xFF, 0xD8, 0xFF];
    for (byte_count, status) in [(MAX_PHOTO_BYTES, 400), (MAX_PHOTO_BYTES + 1, 413)] {
        let mut bytes = jpeg_signature.to_vec();
        bytes.resize(byte_count, 0);
        let photo = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let rejected = call_tool(&client, "log_meal", meal("mcp-photo-2", &photo)).await;
        assert_eq!(rejected.is_error, Some(true));
        let error = rejected.structured_content.unwrap();
        assert_eq!(error["status"], status, "{error}");
    }
    assert_eq!(day().await, json!([removed]));
    client.cancel().await.unwrap();
}
