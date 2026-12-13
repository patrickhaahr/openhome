use crate::common::{call_tool, instructions, start_api};
use pretty_assertions::assert_eq;
use serde_json::json;

#[tokio::test]
async fn nutrition_goal_tools_read_and_set_the_goal_and_pass_errors_and_targets_through() {
    let api = start_api().await;
    let client = api.mcp().await;
    let instructions = instructions(&client);
    assert!(
        instructions.contains("set_nutrition_goal") && instructions.contains("remaining_kcal"),
        "{instructions}"
    );
    assert!(
        instructions.contains("micronutrients") && instructions.contains("cut_down"),
        "{instructions}"
    );

    let goal = call_tool(&client, "nutrition_goal", json!({})).await;
    assert_eq!(goal.is_error, Some(false), "{goal:?}");
    assert_eq!(
        goal.structured_content.unwrap(),
        json!({
            "goal": {"direction": "lose", "rate_kg_per_week": 0.5, "effective_from": null},
            "history": [],
        })
    );

    let set = call_tool(
        &client,
        "set_nutrition_goal",
        json!({"direction": "lean_bulk", "rate_kg_per_week": 0.25}),
    )
    .await;
    assert_eq!(set.is_error, Some(false), "{set:?}");
    let set = set.structured_content.unwrap();
    assert_eq!(set["goal"]["direction"], "lean_bulk", "{set}");
    assert_eq!(set["goal"]["rate_kg_per_week"], 0.25, "{set}");
    assert_eq!(api.get("/api/nutrition/goal").await, set);
    let maintain = call_tool(
        &client,
        "set_nutrition_goal",
        json!({"direction": "maintain"}),
    )
    .await;
    assert_eq!(maintain.is_error, Some(false), "{maintain:?}");
    assert_eq!(
        maintain.structured_content.unwrap()["goal"]["direction"],
        "maintain"
    );

    let invalid = json!({"direction": "lean_bulk", "rate_kg_per_week": 0.5});
    let result = call_tool(&client, "set_nutrition_goal", invalid.clone()).await;
    assert_eq!(result.is_error, Some(true));
    let error = result.structured_content.unwrap();
    assert_eq!(error["status"], 400, "{error}");
    assert_eq!(
        api.request(reqwest::Method::PUT, "/api/nutrition/goal", Some(invalid))
            .await,
        error
    );

    let day = call_tool(&client, "nutrition_day", json!({"day": "2026-10-29"}))
        .await
        .structured_content
        .unwrap();
    assert_eq!(day["targets"]["state"], "unavailable", "{day}");
    assert_eq!(
        day["targets"]["missing"],
        json!(["height", "sex", "birth_date", "body_weight"])
    );
    assert_eq!(day["micronutrients"]["state"], "unavailable", "{day}");
    assert_eq!(
        day["micronutrients"]["missing"],
        json!(["sex", "birth_date"])
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn nutrition_summary_forwards_each_aggregation_and_range_errors_unchanged() {
    let api = start_api().await;
    let client = api.mcp().await;
    let instructions = instructions(&client);
    assert!(
        instructions.contains("nutrition_summary")
            && instructions.contains("missing_days")
            && instructions.contains("lasting_shortfall")
            && instructions.contains("seven_day_average_above_upper_limit"),
        "{instructions}"
    );
    let logged = call_tool(
        &client,
        "log_meal",
        json!({
            "eaten_at": "2026-10-28T08:15:00+01:00",
            "portions": [{"food_id": 1693, "grams": 150}],
            "request_id": "mcp-summary-meal",
        }),
    )
    .await;
    assert_eq!(logged.is_error, Some(false), "{logged:?}");

    for aggregation in ["day", "week", "month"] {
        let arguments =
            json!({"from": "2026-10-01", "to": "2026-10-29", "aggregation": aggregation});
        let summary = call_tool(&client, "nutrition_summary", arguments).await;
        assert_eq!(summary.is_error, Some(false), "{summary:?}");
        let expected = api
            .get(format!(
                "/api/nutrition/summary?from=2026-10-01&to=2026-10-29&aggregation={aggregation}"
            ))
            .await;
        assert_eq!(expected["logged_days"], 1, "{expected}");
        assert_eq!(
            expected["micronutrients"]["state"], "unavailable",
            "{expected}"
        );
        assert_eq!(summary.structured_content, Some(expected), "{aggregation}");
    }

    let too_long = call_tool(
        &client,
        "nutrition_summary",
        json!({"from": "2025-10-01", "to": "2026-10-29", "aggregation": "month"}),
    )
    .await;
    assert_eq!(too_long.is_error, Some(true));
    let error = too_long.structured_content.unwrap();
    assert_eq!(error["status"], 400, "{error}");
    assert_eq!(
        api.get("/api/nutrition/summary?from=2025-10-01&to=2026-10-29&aggregation=month")
            .await,
        error
    );
    client.cancel().await.unwrap();
}
