use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use openhome_api::{
    auth,
    routes::hosts,
    services::hosts::{Action, Probe, Transport},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tower::ServiceExt;
use uuid::Uuid;

#[derive(Clone, Default)]
struct Fixture(Arc<AtomicUsize>);
impl Transport for Fixture {
    fn probe(&self) -> impl Future<Output = Probe> {
        std::future::ready(match self.0.load(Ordering::SeqCst) {
            1 => Probe::Offline,
            2 => Probe::Unknown,
            n => Probe::Online(Uuid::from_u128(n as u128 + 1)),
        })
    }
    fn send(&self, _: Action) -> impl Future<Output = bool> {
        std::future::ready(self.0.load(Ordering::SeqCst) != 3)
    }
}
fn app(host: Fixture) -> Router {
    auth::protect(
        hosts::router(Some(host), None, Some(Fixture::default()), None),
        "test",
    )
}
async fn call(app: &Router, path: &str, key: &str, code: u16) -> serde_json::Value {
    let req = Request::builder()
        .method(if path.ends_with("status") {
            "GET"
        } else {
            "POST"
        })
        .uri(format!("/api/hosts/{path}"))
        .header("authorization", format!("Bearer {key}"))
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let body = to_bytes(res.into_body(), 4096).await.unwrap();
    assert_eq!(status, code, "{body:?}");
    serde_json::from_slice(&body).unwrap()
}
#[tokio::test]
async fn fixed_authenticated_targets_and_commands() {
    let a = app(Fixture::default());
    call(&a, "nika/reboot", "bad", 401).await;
    call(&a, "other/status", "test", 404).await;
    call(&a, "zaza/status", "test", 503).await;
    call(&a, "nika/shell", "test", 404).await;
    assert_eq!(
        call(&a, "nika/status", "test", 200).await["status"],
        "online"
    );
    call(&a, "nika/wake", "test", 409).await;
}
#[tokio::test(start_paused = true)]
async fn reboot_requires_new_boot_and_rejects_repeated_actions() {
    let host = Fixture::default();
    let a = app(host.clone());
    assert_eq!(
        call(&a, "nika/reboot", "test", 202).await["phase"],
        "pending"
    );
    call(&a, "nika/reboot", "test", 409).await;
    call(&a, "nika/shutdown", "test", 409).await;
    tick().await;
    assert_eq!(
        call(&a, "nika/status", "test", 200).await["phase"],
        "pending"
    );
    host.0.store(4, Ordering::SeqCst);
    tick().await;
    assert_eq!(
        call(&a, "nika/status", "test", 200).await["phase"],
        "completed"
    );
    call(&a, "nika/shutdown", "test", 429).await;
}
async fn tick() {
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
}
#[tokio::test(start_paused = true)]
async fn unknown_dispatch_failure_and_timeout() {
    let host = Fixture::default();
    let a = app(host.clone());
    host.0.store(2, Ordering::SeqCst);
    assert_eq!(
        call(&a, "nika/status", "test", 200).await["status"],
        "unknown"
    );
    call(&a, "nika/shutdown", "test", 409).await;
    host.0.store(3, Ordering::SeqCst);
    call(&a, "nika/reboot", "test", 502).await;
    host.0.store(1, Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    call(&a, "nika/wake", "test", 202).await;
    tokio::time::sleep(std::time::Duration::from_secs(125)).await;
    assert_eq!(
        call(&a, "nika/status", "test", 200).await["phase"],
        "timed_out"
    );
}

#[tokio::test(start_paused = true)]
async fn shutdown_needs_two_offline_probes_and_preserves_operation_id() {
    let host = Fixture::default();
    let a = app(host.clone());
    let first = call(&a, "nika/shutdown", "test", 202).await;
    assert!(
        first["operation_id"]
            .as_str()
            .is_some_and(|id| Uuid::parse_str(id).is_ok())
    );
    host.0.store(1, Ordering::SeqCst);
    tick().await;
    assert_eq!(
        call(&a, "nika/status", "test", 200).await["phase"],
        "pending"
    );
    tick().await;
    let result = call(&a, "nika/status", "test", 200).await;
    assert_eq!(result["phase"], "completed");
    assert_eq!(first["operation_id"], result["operation_id"]);
    tokio::time::sleep(std::time::Duration::from_secs(31)).await;
    let second = call(&a, "nika/wake", "test", 202).await;
    assert_ne!(first["operation_id"], second["operation_id"]);
    host.0.store(5, Ordering::SeqCst);
    tick().await;
    assert_eq!(
        call(&a, "nika/status", "test", 200).await["phase"],
        "completed"
    );
}

#[tokio::test]
async fn vivi_can_reboot_and_shut_down_but_has_no_wake_path() {
    for action in ["reboot", "shutdown"] {
        let a = app(Fixture::default());
        call(&a, "vivi/status", "bad", 401).await;
        assert_eq!(call(&a, "vivi/status", "test", 200).await["host"], "vivi");
        call(&a, "vivi/wake", "test", 404).await;
        let result = call(&a, &format!("vivi/{action}"), "test", 202).await;
        assert_eq!(result["action"], action);
    }
}

#[tokio::test]
async fn lili_reboot_survives_restart_but_never_replays_dispatch() {
    let db = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    let host = Fixture::default();
    let start = || async {
        let local = openhome_api::services::hosts::Host::local(host.clone(), db.clone())
            .await
            .unwrap();
        auth::protect(hosts::router(None, None, None, Some(local)), "test")
    };
    let a = start().await;
    call(&a, "lili/wake", "test", 404).await;
    let receipt = call(&a, "lili/reboot", "test", 202).await;
    let restarted = start().await;
    assert_eq!(
        call(&restarted, "lili/status", "test", 200).await["phase"],
        "pending"
    );
    host.0.store(8, Ordering::SeqCst);
    let booted = start().await;
    let result = call(&booted, "lili/status", "test", 200).await;
    assert_eq!(result["phase"], "completed");
    assert_eq!(result["operation_id"], receipt["operation_id"]);
}
