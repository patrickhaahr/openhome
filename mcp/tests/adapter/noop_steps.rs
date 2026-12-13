use crate::common::{API_KEY, call_tool, connect, memory_db, serve, start_mcp, training_log};
use axum::{Json, Router, routing::get};
use openhome_api::routes::noop_push::{PUSH_PATH, PushState};
use openhome_api::services::noop_push::{self, PushToken};
use openhome_api::{AppState, auth, routes};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

const PUSH_TOKEN: &str = "synthetic-steps-push";
const SOURCE: &str = "5d0c3a5e-9b1f-4e7a-8c2d-000000000189";
const IMPORTED: &str = "my-whoop";
const COMPUTED: &str = "my-whoop-noop";

const DAILY_COLUMNS: [&str; 18] = [
    "totalSleepMin",
    "efficiency",
    "deepMin",
    "remMin",
    "lightMin",
    "disturbances",
    "restingHr",
    "avgHrv",
    "recovery",
    "strain",
    "exerciseCount",
    "spo2Pct",
    "skinTempDevC",
    "respRateBpm",
    "steps",
    "activeKcalEst",
    "spo2Red",
    "spo2Ir",
];

fn daily(day: &str, steps: Value, sleep_min: f64) -> Value {
    let mut data: serde_json::Map<String, Value> = DAILY_COLUMNS
        .iter()
        .map(|column| ((*column).to_string(), Value::Null))
        .collect();
    data.insert("steps".into(), steps);
    data.insert("totalSleepMin".into(), json!(sleep_min));
    json!({"type": "record", "key": {"day": day}, "data": data})
}

fn daily_batch(device: &str, batch: &str, replacement: &str, records: &[Value]) -> String {
    let header = json!({
        "type": "batch", "protocolVersion": "1.0", "batchId": batch,
        "sourceId": SOURCE, "deviceId": device, "stream": "dailyMetric",
        "recordCount": records.len(), "delivery": "replace_window",
        "startCursor": null, "endCursor": null,
        "window": {
            "replacementId": replacement, "selector": "day",
            "startInclusive": "2026-03-02", "endExclusive": "2026-03-06",
            "part": 1, "parts": 1,
        },
    });
    let mut entity = String::new();
    for line in std::iter::once(&header).chain(records) {
        entity.push_str(&line.to_string());
        entity.push('\n');
    }
    entity
}

async fn start_receiver() -> String {
    let noop_db = memory_db().await;
    noop_push::initialize(&noop_db).await.unwrap();
    let push = routes::noop_push::router(PushState {
        db: noop_db.clone(),
        token: PushToken::new(PUSH_TOKEN.into()).unwrap(),
    });
    let api = auth::protect(
        routes::fitness_and_training().with_state(AppState {
            db: training_log().await,
            noop_db,
        }),
        API_KEY,
    );
    format!("http://{}", serve(api.merge(push)).await)
}

async fn push(http: &reqwest::Client, url: &str, entity: String) -> Value {
    let response = http
        .post(format!("{url}{PUSH_PATH}"))
        .bearer_auth(PUSH_TOKEN)
        .header("content-type", "application/x-ndjson")
        .body(entity)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    response.json().await.unwrap()
}

#[tokio::test]
async fn daily_tools_preserve_and_explain_motion_estimates() {
    let steps = json!({"value": 2684, "unit": "count", "source": "openhome-motion-estimate"});
    let day = json!({"day": "2026-03-05", "steps": steps});
    let context = json!({"days": [day]});
    let upstream = Router::new()
        .route(
            "/api/training/days/2026-03-05/recovery",
            get(move || async move { Json(day) }),
        )
        .route(
            "/api/training/context/2026-03-05/2026-03-05",
            get(move || async move { Json(context) }),
        );
    let url = format!("http://{}", serve(upstream).await);
    let client = connect(&start_mcp(&url, API_KEY).await, API_KEY)
        .await
        .unwrap();
    let tools = client.list_all_tools().await.unwrap();
    for (name, args, pointer) in [
        ("recovery_on_day", json!({"day":"2026-03-05"}), "/steps"),
        (
            "training_context",
            json!({"from_day":"2026-03-05","to_day":"2026-03-05"}),
            "/days/0/steps",
        ),
    ] {
        let result = call_tool(&client, name, args).await;
        assert_eq!(result.is_error, Some(false));
        assert_eq!(
            result.structured_content.unwrap().pointer(pointer),
            Some(&steps)
        );
        let tool = tools.iter().find(|t| t.name == name).unwrap();
        let description = tool.description.as_deref().unwrap();
        assert!(description.contains("openhome-motion-estimate"));
        assert!(description.contains("estimated steps"));
    }
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn pushed_daily_steps_reach_training_context_with_unit_and_source() {
    let url = start_receiver().await;
    let http = reqwest::Client::new();
    let imported = push(
        &http,
        &url,
        daily_batch(
            IMPORTED,
            "8b8e4f0e-1890-4189-8189-000000000001",
            "8b8e4f0e-1890-4189-8189-000000000002",
            &[
                daily("2026-03-02", json!(8421), 401.5),
                daily("2026-03-03", json!(0), 388.0),
                daily("2026-03-05", Value::Null, 395.0),
            ],
        ),
    )
    .await;
    let computed = push(
        &http,
        &url,
        daily_batch(
            COMPUTED,
            "8b8e4f0e-1890-4189-8189-000000000003",
            "8b8e4f0e-1890-4189-8189-000000000004",
            &[],
        ),
    )
    .await;
    let client = connect(&start_mcp(&url, API_KEY).await, API_KEY)
        .await
        .unwrap();

    let result = call_tool(
        &client,
        "training_context",
        json!({"from_day": "2026-03-02", "to_day": "2026-03-05"}),
    )
    .await;
    let api: Value = http
        .get(format!("{url}/api/training/context/2026-03-02/2026-03-05"))
        .bearer_auth(API_KEY)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    client.cancel().await.unwrap();

    assert_eq!(imported["acceptedRows"], 3);
    assert_eq!(computed["acceptedRows"], 0);
    assert_eq!(result.is_error, Some(false));
    assert_eq!(result.structured_content, Some(api.clone()));
    let days = api["days"].as_array().unwrap();
    let steps: Vec<(&str, &Value)> = days
        .iter()
        .map(|day| (day["day"].as_str().unwrap(), &day["steps"]))
        .collect();
    assert_eq!(
        steps,
        [
            (
                "2026-03-02",
                &json!({"value": 8421, "unit": "count", "source": IMPORTED})
            ),
            (
                "2026-03-03",
                &json!({"value": 0, "unit": "count", "source": IMPORTED})
            ),
            (
                "2026-03-04",
                &json!({"value": null, "unit": "count", "source": null})
            ),
            (
                "2026-03-05",
                &json!({"value": null, "unit": "count", "source": null})
            ),
        ]
    );
    assert!(
        days.iter()
            .all(|day| day["noop"]["recovery"]["coverage"]["daily_metrics"] == "covered")
    );
}
