use super::request;
use crate::common::{send_request_with_method, test_app, test_app_with_db};
use axum::Router;
use http::Method;
use http::StatusCode;
use serde_json::json;

fn sample_workout_body() -> serde_json::Value {
    json!({
        "date": "2026-08-23",
        "name": "Pull day",
        "notes": "Felt strong",
        "exercises": [
            {
                "exercise_id": 11,
                "order_index": 0,
                "notes": "grip gave out",
                "sets": [
                    { "set_number": 1, "reps": 10, "weight_kg": null, "rpe": 8 },
                    { "set_number": 2, "reps": 8, "weight_kg": 5.0, "rpe": 9 }
                ]
            },
            {
                "exercise_id": 1,
                "order_index": 1,
                "sets": [
                    { "set_number": 1, "duration_seconds": 12, "weight_kg": null, "rpe": 7 }
                ]
            }
        ]
    })
}

async fn create_sample_workout(app: &Router) -> serde_json::Value {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/workouts",
        Some(sample_workout_body()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create failed: {body}");
    body
}

#[tokio::test]
async fn test_create_workout_with_nested_exercises_and_sets() {
    let app = test_app().await;

    let (status, body) = request(
        &app,
        Method::POST,
        "/api/workouts",
        Some(sample_workout_body()),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert!(body["id"].is_number());
    assert_eq!(body["date"], "2026-08-23");
    assert_eq!(body["name"], "Pull day");
    let exercises = body["exercises"].as_array().unwrap();
    assert_eq!(exercises.len(), 2);
    assert_eq!(exercises[0]["exercise"]["name"], "Pull-up");
    assert_eq!(exercises[0]["sets"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn test_get_workout_embeds_exercises_and_sets_in_order() {
    let app = test_app().await;
    let created = create_sample_workout(&app).await;
    let id = created["id"].as_i64().unwrap();

    let (status, body) = request(&app, Method::GET, &format!("/api/workouts/{id}"), None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], id);
    assert_eq!(body["date"], "2026-08-23");
    assert_eq!(body["name"], "Pull day");
    assert_eq!(body["notes"], "Felt strong");
    assert!(body.get("body_weight_kg").is_none());

    let exercises = body["exercises"].as_array().unwrap();
    assert_eq!(exercises.len(), 2);
    assert_eq!(exercises[0]["exercise"]["name"], "Pull-up");
    assert_eq!(exercises[0]["exercise"]["category"], "calisthenics");
    assert_eq!(exercises[0]["order_index"], 0);
    assert_eq!(exercises[0]["notes"], "grip gave out");
    assert_eq!(exercises[1]["exercise"]["name"], "Planche Hold");

    let sets = exercises[0]["sets"].as_array().unwrap();
    assert_eq!(sets.len(), 2);
    assert_eq!(sets[0]["set_number"], 1);
    assert_eq!(sets[0]["reps"], 10);
    assert_eq!(sets[0]["weight_kg"], serde_json::Value::Null);
    assert_eq!(sets[0]["rpe"], 8);
    assert_eq!(sets[1]["weight_kg"], 5.0);

    let hold_sets = exercises[1]["sets"].as_array().unwrap();
    assert_eq!(hold_sets[0]["duration_seconds"], 12);
    assert_eq!(hold_sets[0]["reps"], serde_json::Value::Null);
}

#[tokio::test]
async fn repeated_entries_keep_separate_sets_and_stable_order_when_indices_tie() {
    let app = test_app().await;
    let payload = json!({
        "date": "2026-10-25",
        "exercises": [
            {"exercise_id": 11, "order_index": 1, "notes": "last", "sets": []},
            {"exercise_id": 11, "order_index": 0, "notes": "first", "sets": [
                {"set_number": 2, "reps": 11},
                {"set_number": 1, "reps": 12},
                {"set_number": 1, "reps": 8}
            ]},
            {"exercise_id": 11, "order_index": 0, "notes": "second", "sets": [
                {"set_number": 1, "reps": 5}
            ]}
        ]
    });
    let (status, created) = request(&app, Method::POST, "/api/workouts", Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let uri = format!("/api/workouts/{}", created["id"]);
    let (status, body) = request(&app, Method::GET, &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, created);
    let entries = body["exercises"].as_array().unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0]["notes"], "first");
    let sets = entries[0]["sets"].as_array().unwrap();
    assert_eq!(
        sets.iter().map(|s| &s["reps"]).collect::<Vec<_>>(),
        [12, 8, 11]
    );
    assert_eq!(entries[1]["notes"], "second");
    assert_eq!(entries[1]["sets"][0]["reps"], 5);
    assert_eq!(entries[2]["notes"], "last");
    assert_eq!(entries[2]["sets"], json!([]));
}

#[tokio::test]
async fn test_get_workout_404_for_unknown_id() {
    let app = test_app().await;

    let (status, _) = request(&app, Method::GET, "/api/workouts/99999", None).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_list_workouts_newest_first_with_filters() {
    let app = test_app().await;

    for (date, name) in [
        ("2026-08-01", "Week 1"),
        ("2026-08-15", "Week 3"),
        ("2026-08-23", "Week 4"),
    ] {
        let mut body = sample_workout_body();
        body["date"] = json!(date);
        body["name"] = json!(name);
        let (status, _) = request(&app, Method::POST, "/api/workouts", Some(body)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, list) = request(&app, Method::GET, "/api/workouts", None).await;
    assert_eq!(status, StatusCode::OK);
    let workouts = list.as_array().unwrap();
    assert_eq!(workouts.len(), 3);
    assert_eq!(workouts[0]["name"], "Week 4");
    assert_eq!(workouts[2]["name"], "Week 1");
    assert!(workouts[0]["id"].is_number());
    assert!(workouts[0]["date"].is_string());
    assert_eq!(workouts[0]["exercises"][0]["sets"][1]["weight_kg"], 5.0);

    let (status, filtered) = request(
        &app,
        Method::GET,
        "/api/workouts?from=2026-08-10&to=2026-08-20",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let workouts = filtered.as_array().unwrap();
    assert_eq!(workouts.len(), 1);
    assert_eq!(workouts[0]["name"], "Week 3");

    let (status, limited) = request(&app, Method::GET, "/api/workouts?limit=2", None).await;
    assert_eq!(status, StatusCode::OK);
    let workouts = limited.as_array().unwrap();
    assert_eq!(workouts.len(), 2);
    assert_eq!(workouts[0]["name"], "Week 4");
    assert_eq!(workouts[1]["name"], "Week 3");
}

#[tokio::test]
async fn test_patch_workout_updates_fields_and_replaces_sets() {
    let app = test_app().await;
    let created = create_sample_workout(&app).await;
    let id = created["id"].as_i64().unwrap();

    let patch = json!({
        "name": "Pull day (revised)",
        "notes": " shortened rest ",
        "exercises": [
            {
                "exercise_id": 11,
                "order_index": 0,
                "sets": [
                    { "set_number": 1, "reps": 12, "weight_kg": 2.5, "rpe": 9 }
                ]
            }
        ]
    });
    let (status, body) = request(
        &app,
        Method::PATCH,
        &format!("/api/workouts/{id}"),
        Some(patch),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Pull day (revised)");
    assert!(body.get("body_weight_kg").is_none());

    let (status, fetched) = request(&app, Method::GET, &format!("/api/workouts/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    let exercises = fetched["exercises"].as_array().unwrap();
    assert_eq!(exercises.len(), 1, "old nested exercises must be replaced");
    let sets = exercises[0]["sets"].as_array().unwrap();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0]["reps"], 12);
    assert_eq!(sets[0]["weight_kg"], 2.5);
}

#[tokio::test]
async fn test_patch_workout_null_clears_optional_fields_absent_keeps() {
    let app = test_app().await;
    let created = create_sample_workout(&app).await;
    let id = created["id"].as_i64().unwrap();

    let (status, body) = request(
        &app,
        Method::PATCH,
        &format!("/api/workouts/{id}"),
        Some(json!({ "name": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], serde_json::Value::Null);
    assert_eq!(body["notes"], "Felt strong");
    assert!(body.get("body_weight_kg").is_none());

    let (status, body) = request(
        &app,
        Method::PATCH,
        &format!("/api/workouts/{id}"),
        Some(json!({ "notes": "updated" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["notes"], "updated");
    assert_eq!(body["name"], serde_json::Value::Null);

    let (status, fetched) = request(&app, Method::GET, &format!("/api/workouts/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched["name"], serde_json::Value::Null);
}

#[tokio::test]
async fn test_delete_workout_removes_children() {
    let app = test_app().await;
    let created = create_sample_workout(&app).await;
    let id = created["id"].as_i64().unwrap();

    let (status, _) = request(&app, Method::DELETE, &format!("/api/workouts/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = request(&app, Method::GET, &format!("/api/workouts/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_create_workout_rolls_back_on_bad_exercise_reference() {
    let app = test_app().await;

    let mut body = sample_workout_body();
    body["exercises"][1]["exercise_id"] = json!(99999);

    let (status, _) = request(&app, Method::POST, "/api/workouts", Some(body)).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, list) = request(&app, Method::GET, "/api/workouts", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(list.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn test_create_workout_rejects_set_without_reps_or_duration() {
    let app = test_app().await;

    let mut body = sample_workout_body();
    body["exercises"][0]["sets"][0] = json!({ "set_number": 1, "weight_kg": 5.0 });

    let (status, response) = request(&app, Method::POST, "/api/workouts", Some(body)).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(response["error"].as_str().unwrap().contains("reps"));
}

#[tokio::test]
async fn test_create_workout_rejects_rpe_out_of_range() {
    let app = test_app().await;

    for rpe in [0, 11] {
        let mut body = sample_workout_body();
        body["exercises"][0]["sets"][0]["rpe"] = json!(rpe);

        let (status, _) = request(&app, Method::POST, "/api/workouts", Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "rpe {rpe}");
    }
}

#[tokio::test]
async fn test_create_workout_rejects_missing_date() {
    let app = test_app().await;

    let mut body = sample_workout_body();
    body.as_object_mut().unwrap().remove("date");

    let (status, _) = request(&app, Method::POST, "/api/workouts", Some(body)).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_create_workout_rejects_non_iso_date() {
    let app = test_app().await;

    let mut body = sample_workout_body();
    body["date"] = json!("08/23/2026");

    let (status, response) = request(&app, Method::POST, "/api/workouts", Some(body)).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(response["error"].as_str().unwrap().contains("YYYY-MM-DD"));
}

#[tokio::test]
async fn test_create_workout_normalizes_unpadded_date() {
    let app = test_app().await;

    let mut body = sample_workout_body();
    body["date"] = json!("2026-8-3");

    let (status, response) = request(&app, Method::POST, "/api/workouts", Some(body)).await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(response["date"], "2026-08-03");
}

#[tokio::test]
async fn test_delete_exercise_conflict_when_logged_in_workout() {
    let app = test_app().await;
    create_sample_workout(&app).await;

    let (_, response) = request(&app, Method::GET, "/api/exercises", None).await;
    let pull_up = response
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Pull-up")
        .unwrap();
    let id = pull_up["id"].as_i64().unwrap();

    let (status, body) = request(&app, Method::DELETE, &format!("/api/exercises/{id}"), None).await;

    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body["error"].as_str().is_some());
}

#[tokio::test]
async fn test_workouts_require_auth() {
    let app = test_app().await;

    let (status, _) = send_request_with_method(app, "/api/workouts", Method::GET, None, None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn list_and_snapshot_include_complete_workouts_in_the_same_order() {
    let app = test_app().await;
    let mut first = sample_workout_body();
    first["exercises"][0]["sets"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "set_number": 3, "reps": 6, "weight_kg": 1.0000000000000002
        }));
    let (status, first) = request(&app, Method::POST, "/api/workouts", Some(first)).await;
    assert_eq!(status, StatusCode::CREATED);
    let mut second = sample_workout_body();
    second["exercises"] = json!([]);
    let (created, second) = request(&app, Method::POST, "/api/workouts", Some(second)).await;
    assert_eq!(created, StatusCode::CREATED);
    let id = first["id"].as_i64().unwrap();
    let path = format!("/api/workouts/{id}");
    let (edited, _) = request(
        &app,
        Method::PATCH,
        &path,
        Some(json!({
            "notes": "corrected", "client_revision": 5
        })),
    )
    .await;
    assert_eq!(edited, StatusCode::OK);
    let (status, first) = request(&app, Method::GET, &path, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        first["exercises"][0]["sets"][2]["weight_kg"],
        json!(1.0000000000000002)
    );

    let (status, snapshot) = request(&app, Method::GET, "/api/fitness/snapshot", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(snapshot["workouts"], json!([second, first]));
    assert_eq!(snapshot["workouts"][1]["client_revision"], 5);
    assert_eq!(snapshot["workouts"][1]["notes"], "corrected");
    assert_eq!(
        snapshot["workouts"][1]["exercises"][0]["sets"][2]["weight_kg"],
        json!(1.0000000000000002)
    );
    for (field, path) in [
        ("exercises", "/api/exercises"),
        ("profile", "/api/profile"),
        ("body_weight", "/api/body_weight"),
    ] {
        let (status, body) = request(&app, Method::GET, path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(snapshot[field], body);
    }
    for (query, expected) in [
        ("", json!([second, first])),
        ("?limit=1", json!([second])),
        ("?from=2026-08-24", json!([])),
        ("?to=2026-08-23", json!([second, first])),
    ] {
        let path = format!("/api/workouts{query}");
        let (status, page) = request(&app, Method::GET, &path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(page, expected, "{query}");
        if query.is_empty() {
            assert_eq!(
                page[1]["exercises"][0]["sets"][2]["weight_kg"],
                json!(1.0000000000000002)
            );
        }
    }
}

#[tokio::test]
async fn authenticated_snapshot_includes_history_beyond_both_page_limits() {
    let (app, state) = test_app_with_db().await;
    let path = "/api/fitness/snapshot";
    let (status, _) = send_request_with_method(app.clone(), path, Method::GET, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let first = create_sample_workout(&app).await;
    sqlx::raw_sql(
        "WITH RECURSIVE n(i) AS (SELECT 2 UNION ALL SELECT i+1 FROM n WHERE i < 620)
         INSERT INTO workouts(id,date) SELECT i,'2026-08-23' FROM n;
         WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i < 539)
         INSERT INTO body_weight(date,weight_kg) SELECT date('2024-01-01', '+'||i||' days'),70 + i/100.0 FROM n;",
    )
    .execute(&state.db)
    .await
    .unwrap();
    let (status, profile) = request(
        &app,
        Method::PATCH,
        "/api/profile",
        Some(json!({"height_cm":178.5,"client_revision":4})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, snapshot) = request(&app, Method::GET, path, None).await;
    assert_eq!(status, StatusCode::OK);
    let workouts = snapshot["workouts"].as_array().unwrap();
    assert_eq!(workouts.len(), 620);
    assert!(
        workouts
            .iter()
            .zip((1..=620).rev())
            .all(|(row, id)| row["id"] == id)
    );
    assert_eq!(workouts.last(), Some(&first));
    let weights = snapshot["body_weight"].as_array().unwrap();
    assert_eq!(weights.len(), 540);
    assert_eq!(weights[0]["date"], "2024-01-01");
    assert_eq!(weights[539]["weight_kg"], 75.39);
    assert_eq!(snapshot["profile"], profile);
    for path in ["/api/workouts?limit=999", "/api/body_weight?limit=999"] {
        let (status, page) = request(&app, Method::GET, path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(page.as_array().unwrap().len(), 500);
    }
}
