use super::request;
use crate::common::{send_request_with_method, test_app};
use http::Method;
use http::StatusCode;
use serde_json::json;

#[tokio::test]
async fn test_body_weight_record_and_list_sorted_by_date() {
    let app = test_app().await;

    for (date, weight) in [
        ("2026-09-05", 75.5),
        ("2026-09-01", 76.0),
        ("2026-09-03", 75.2),
    ] {
        let (status, body) = request(
            &app,
            Method::POST,
            "/api/body_weight",
            Some(json!({ "date": date, "weight_kg": weight })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "post {date}: {body}");
        assert_eq!(body["date"], date);
        assert_eq!(body["weight_kg"], weight);
        assert!(body["id"].is_number());
    }

    let (status, list) = request(&app, Method::GET, "/api/body_weight", None).await;
    assert_eq!(status, StatusCode::OK);
    let entries = list.as_array().unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0]["date"], "2026-09-01");
    assert_eq!(entries[1]["date"], "2026-09-03");
    assert_eq!(entries[2]["date"], "2026-09-05");
    assert_eq!(entries[0]["weight_kg"], 76.0);

    let (status, filtered) = request(
        &app,
        Method::GET,
        "/api/body_weight?from=2026-09-02&to=2026-09-04",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let entries = filtered.as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["date"], "2026-09-03");
}

#[tokio::test]
async fn test_body_weight_ships_empty_and_conflicts_on_duplicate_date() {
    let app = test_app().await;

    let (status, list) = request(&app, Method::GET, "/api/body_weight", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(list.as_array().unwrap().is_empty());

    let (status, _) = request(
        &app,
        Method::POST,
        "/api/body_weight",
        Some(json!({ "date": "2026-09-05", "weight_kg": 75.5 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, response) = request(
        &app,
        Method::POST,
        "/api/body_weight",
        Some(json!({ "date": "2026-09-05", "weight_kg": 74.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(response["error"].as_str().unwrap().contains("2026-09-05"));
}

#[tokio::test]
async fn test_body_weight_rejects_bad_input() {
    let app = test_app().await;

    let (status, response) = request(
        &app,
        Method::POST,
        "/api/body_weight",
        Some(json!({ "date": "09/05/2026", "weight_kg": 75.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(response["error"].as_str().unwrap().contains("YYYY-MM-DD"));

    let (status, _) = request(
        &app,
        Method::POST,
        "/api/body_weight",
        Some(json!({ "date": "2026-09-05" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_body_weight_requires_auth() {
    let app = test_app().await;

    let (status, _) =
        send_request_with_method(app, "/api/body_weight", Method::GET, None, None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn scale_history_backfills_once_without_exposing_raw_samples_or_changing_manual_rows() {
    let (app, state) = crate::common::test_app_with_db().await;
    let (status, _) = request(
        &app,
        Method::POST,
        "/api/body_weight",
        Some(json!({"date":"2026-07-12","weight_kg":81.0})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    for (date, seconds, words) in [
        (
            "2026-07-10",
            1_783_684_800u32,
            [1601u16, 512, 220, 570, 410, 56, 1410, 2240, 201],
        ),
        (
            "2026-07-11",
            1_783_771_200,
            [1601, 0, 0, 0, 0, 0, 1410, 2240, 201],
        ),
    ] {
        let sample: Vec<_> = seconds
            .to_be_bytes()
            .into_iter()
            .chain(words.into_iter().flat_map(u16::to_be_bytes))
            .collect();
        sqlx::query("INSERT INTO body_weight (date,weight_kg,bf700_measured_at,bf700_sample) VALUES (?,80.05,?,?)")
            .bind(date).bind(seconds).bind(sample).execute(&state.db).await.unwrap();
    }
    for _ in 0..2 {
        openhome_api::services::scale::backfill(&state.db)
            .await
            .unwrap();
    }
    let (status, list) = request(&app, Method::GET, "/api/body_weight", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 3);
    assert_eq!(list[0]["weight_kg"], 80.05);
    assert_eq!(
        list[0]["composition"],
        json!({
            "measured_at":"2026-07-10T12:00:00Z", "impedance_ohm":512, "body_fat_pct":22.0,
            "body_water_pct":57.0,"muscle_pct":41.0,"bone_mass_kg":2.8,"bmr_kcal_per_day":1410,
            "amr_kcal_per_day":2240,"bmi":20.1,"body_fat_kg":17.61,"body_water_kg":45.63,"muscle_kg":32.82
        })
    );
    assert!(list[0].get("bf700_sample").is_none());
    assert_eq!(list[1]["composition"]["amr_kcal_per_day"], 2240);
    assert!(list[1]["composition"]["body_water_kg"].is_null());
    assert_eq!(list[2]["weight_kg"], 81.0);
    assert!(list[2].get("composition").is_none());
}
