use super::mirror::Mirror;
use super::mirror::Window;
use crate::common::send_request;
use axum::Router;
use axum::http::StatusCode;
use chrono::Duration;
use openhome_api::services::training::CalendarDay;
use pretty_assertions::assert_eq;
use serde_json::Value;
use serde_json::json;

pub(crate) const API_KEY: &str = "test-api-key";

pub(crate) const SOURCE: &str = "81906e30-187d-4546-8f8a-9949b82d62fa";

pub(crate) const IMPORTED: &str = "my-whoop";

pub(crate) const COMPUTED: &str = "my-whoop-noop";

pub(crate) fn day(text: &str) -> CalendarDay {
    CalendarDay::parse(text).unwrap()
}

pub(crate) fn at(text: &str, offset: Duration) -> i64 {
    (day(text).start() + offset).timestamp()
}

pub(crate) use super::mirror::noop_workout;
pub(crate) use super::recovery_support::daily;

pub(crate) async fn mirror(
    from: &'static str,
    to: &'static str,
    imported: &[Value],
    computed: &[Value],
    workouts: &[Value],
    pushed: &str,
) -> Mirror {
    let mut mirror = Mirror::empty().await;
    let days = Window::Days(from, to);
    let from_ts = day(from).start().timestamp();
    let to_ts = day(to).start().timestamp();
    for (device, rows, device_workouts) in
        [(IMPORTED, imported, workouts), (COMPUTED, computed, &[])]
    {
        mirror.push(SOURCE, device, days, rows, pushed).await;
        mirror
            .push(SOURCE, device, Window::Starts(from_ts, to_ts), &[], pushed)
            .await;
        mirror
            .push(
                SOURCE,
                device,
                Window::WorkoutStarts(from_ts, to_ts),
                device_workouts,
                pushed,
            )
            .await;
    }
    mirror
}

pub(crate) async fn context(
    app: &Router,
    from: &str,
    to: &str,
    key: Option<&str>,
) -> (StatusCode, Value) {
    send_request(
        app.clone(),
        &format!("/api/training/context/{from}/{to}"),
        key,
    )
    .await
}

pub(crate) async fn context_ok(app: &Router, from: &str, to: &str) -> Value {
    let (status, body) = context(app, from, to, Some(API_KEY)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

pub(crate) fn sync(recovery: &str, workouts: &str, coverage: &str) -> Value {
    json!({
        "recovery": {
            "freshness": recovery,
            "coverage": {"daily_metrics": coverage, "sleep_sessions": coverage},
        },
        "workouts": {"freshness": workouts, "coverage": {"workouts": coverage}},
    })
}
