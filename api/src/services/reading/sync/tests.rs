use std::sync::{Arc, Mutex};

use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

use super::*;
use crate::{routes::reading, services::integrations::vault};

#[derive(Default, PartialEq)]
enum Scenario {
    #[default]
    Normal,
    Throttle,
    Missing,
    Excluded,
    RejectFirst,
    ConcurrentEdit,
    LostResponse,
}

#[derive(Default)]
struct Account {
    scenario: Scenario,
    progress: i64,
    complete: bool,
    saves: usize,
}

impl Account {
    fn respond(&mut self, request: &wiremock::Request) -> ResponseTemplate {
        if self.scenario == Scenario::Throttle {
            return ResponseTemplate::new(429).insert_header("Retry-After", "720");
        }
        let body: Value = request.body_json().unwrap();
        let query = body["query"].as_str().unwrap();
        let mut data = if query.contains("Membership") {
            let entries = if self.scenario == Scenario::Excluded {
                json!([{"id":91}])
            } else {
                json!([])
            };
            json!({"Viewer":{"id":77},"Page":{"mediaList":entries}})
        } else if query.contains("Viewer") {
            json!({"Viewer": {"id": 77}})
        } else if query.contains("SaveMediaListEntry") {
            let variables = &body["variables"];
            if self.scenario == Scenario::RejectFirst && variables["id"] == 91 {
                return ResponseTemplate::new(400);
            }
            if self.scenario == Scenario::Missing {
                assert_eq!(variables["mediaId"], 101);
                self.scenario = Scenario::Normal;
            }
            self.saves += 1;
            self.progress = variables["progress"].as_i64().unwrap();
            self.complete = variables["status"] == "COMPLETED";
            if self.scenario == Scenario::LostResponse {
                return ResponseTemplate::new(502);
            }
            json!({"SaveMediaListEntry": variables})
        } else if matches!(self.scenario, Scenario::Missing | Scenario::Excluded) {
            json!({"Page":{"pageInfo":{"hasNextPage":false},"mediaList":[]}})
        } else {
            if self.scenario == Scenario::ConcurrentEdit && body["variables"]["mediaId"].is_number()
            {
                self.progress = 9;
            }
            let status = if self.complete {
                "COMPLETED"
            } else {
                "CURRENT"
            };
            json!({"Page":{"pageInfo":{"hasNextPage":false},"mediaList":[{
                "id":91,"mediaId":101,"userId":77,"status":status,
                "progress":self.progress,"progressVolumes":0,
                "media":{"format":"MANGA","chapters":12,"volumes":2,
                         "title":{"userPreferred":"Moonlight"}}
            }]}})
        };
        if self.scenario == Scenario::RejectFirst
            && let Some(entries) = data["Page"]["mediaList"].as_array()
        {
            let mut other = entries[0].clone();
            other["id"] = json!(92);
            other["mediaId"] = json!(102);
            data["Page"]["mediaList"] = json!([entries[0], other]);
        }
        ResponseTemplate::new(200).set_body_json(json!({"data":data}))
    }
}

struct Harness {
    db: SqlitePool,
    providers: Providers,
    app: Router,
    account: Arc<Mutex<Account>>,
    server: MockServer,
}

impl Harness {
    async fn new() -> Self {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        sqlx::query("INSERT INTO household_users VALUES ('a','Alex'),('b','Robin')")
            .execute(&db)
            .await
            .unwrap();
        let server = MockServer::start().await;
        let account = Arc::new(Mutex::new(Account::default()));
        let upstream = account.clone();
        Mock::given(path("/anilist"))
            .respond_with(move |req: &wiremock::Request| upstream.lock().unwrap().respond(req))
            .mount(&server)
            .await;
        let providers = Providers::fixture(&server.uri());
        let app = reading::router(providers.clone()).with_state(AppState {
            db: db.clone(),
            noop_db: db.clone(),
        });
        Self {
            db,
            providers,
            app,
            account,
            server,
        }
    }

    async fn call(
        &self,
        method: &str,
        owner: &str,
        suffix: &str,
        body: Value,
        expected: u16,
    ) -> Value {
        let session = vault::test_session(&self.db, owner).await;
        let response = self
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(format!("/api/household-users/{owner}/reading{suffix}"))
                    .header("Content-Type", "application/json")
                    .header("x-member-session", session)
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 100_000).await.unwrap();
        assert_eq!(status, expected, "{bytes:?}");
        if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        }
    }

    async fn connect(&self, owner: &str) {
        self.call("PUT", owner, "/connections/anilist", json!({}), 204)
            .await;
    }

    async fn library(&self, owner: &str) -> Value {
        self.call("GET", owner, "", Value::Null, 200).await["entries"].clone()
    }

    async fn edit(&self, status: &str, progress: i64) {
        let entry = &self.library("a").await[0];
        let id = entry["id"].as_str().unwrap();
        self.call(
            "PATCH",
            "a",
            &format!("/entries/{id}"),
            json!({"revision": entry["revision"],"status":status,"progress":progress}),
            200,
        )
        .await;
    }

    async fn phase(&self, owner: &str) -> Value {
        self.call("GET", owner, "/connections", Value::Null, 200)
            .await[0]
            .clone()
    }

    async fn tick(&self) {
        sqlx::query("UPDATE reading_connections SET next_at = 0")
            .execute(&self.db)
            .await
            .unwrap();
        worker::poll(&self.db, &self.providers, "anilist")
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn explicit_completion_syncs_both_ways_and_disconnect_preserves_local_history() {
    let h = Harness::new().await;
    h.tick().await;
    assert!(h.server.received_requests().await.unwrap().is_empty());
    h.connect("a").await;
    h.tick().await;
    h.edit("complete", 12).await;
    h.tick().await;
    assert!(h.account.lock().unwrap().complete);
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().saves, 1);
    {
        let mut remote = h.account.lock().unwrap();
        remote.progress = 7;
        remote.complete = false;
    }
    h.tick().await;
    assert_eq!(h.library("a").await[0]["status"], "reading");
    assert_eq!(h.library("a").await[0]["progress"], 7);
    h.account.lock().unwrap().complete = true;
    h.tick().await;
    assert_eq!(h.library("a").await[0]["status"], "complete");
    assert_eq!(h.account.lock().unwrap().saves, 1);
    h.call("DELETE", "a", "/connections/anilist", Value::Null, 204)
        .await;
    h.edit("reading", 3).await;
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().saves, 1);
    h.connect("a").await;
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().progress, 3);
    assert_eq!(h.library("a").await.as_array().unwrap().len(), 1);
    assert!(h.library("b").await.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn conflicts_are_owner_and_revision_scoped_and_resolve_without_echoes() {
    let h = Harness::new().await;
    h.connect("a").await;
    h.tick().await;
    h.edit("reading", 2).await;
    h.account.lock().unwrap().progress = 5;
    h.tick().await;
    let conflict = &h.phase("a").await["conflicts"][0];
    assert_eq!(conflict["progress"], 5);
    assert_eq!(h.library("a").await[0]["progress"], 2);
    let resolve = "/connections/anilist/resolve";
    let stale = json!({"entry_id":conflict["entry_id"],"conflict_id":conflict["conflict_id"],"choice":"remote"});
    h.call("POST", "b", resolve, stale.clone(), 409).await;
    h.edit("reading", 4).await;
    h.call("POST", "a", resolve, stale, 409).await;
    h.tick().await;
    let current = &h.phase("a").await["conflicts"][0];
    h.call(
        "POST",
        "a",
        resolve,
        json!({"entry_id":current["entry_id"],
        "conflict_id":current["conflict_id"],"choice":"remote"}),
        204,
    )
    .await;
    h.tick().await;
    assert_eq!(h.library("a").await[0]["progress"], 5);
    assert_eq!(h.account.lock().unwrap().saves, 0);
    h.edit("reading", 3).await;
    h.account.lock().unwrap().progress = 8;
    h.tick().await;
    let current = &h.phase("a").await["conflicts"][0];
    h.call(
        "POST",
        "a",
        resolve,
        json!({"entry_id":current["entry_id"],
        "conflict_id":current["conflict_id"],"choice":"local"}),
        204,
    )
    .await;
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().progress, 3);
    assert_eq!(h.account.lock().unwrap().saves, 1);
}

#[tokio::test]
async fn lost_response_followed_by_local_rewind_preserves_the_newest_intent() {
    let h = Harness::new().await;
    h.connect("a").await;
    h.tick().await;
    h.edit("reading", 5).await;
    h.account.lock().unwrap().scenario = Scenario::LostResponse;
    h.tick().await;
    assert_eq!(h.phase("a").await["state"], "retrying");
    h.edit("reading", 0).await;
    h.account.lock().unwrap().scenario = Scenario::Normal;
    sqlx::query("DELETE FROM reading_provider_limits")
        .execute(&h.db)
        .await
        .unwrap();
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().progress, 0);
    assert_eq!(h.library("a").await[0]["progress"], 0);
}

#[tokio::test]
async fn throttle_survives_reconnect_and_a_second_owner_cannot_share_the_account() {
    let h = Harness::new().await;
    h.connect("a").await;
    h.account.lock().unwrap().scenario = Scenario::Throttle;
    h.tick().await;
    h.call("DELETE", "a", "/connections/anilist", Value::Null, 204)
        .await;
    h.connect("a").await;
    h.account.lock().unwrap().scenario = Scenario::Normal;
    h.tick().await;
    assert_eq!(h.server.received_requests().await.unwrap().len(), 1);
    let remaining: i64 =
        sqlx::query_scalar("SELECT retry_at - unixepoch() FROM reading_provider_limits")
            .fetch_one(&h.db)
            .await
            .unwrap();
    assert!(remaining > 600);
    sqlx::query("DELETE FROM reading_provider_limits")
        .execute(&h.db)
        .await
        .unwrap();
    h.tick().await;
    h.connect("b").await;
    worker::poll(&h.db, &h.providers, "anilist").await.unwrap();
    assert_eq!(h.phase("b").await["state"], "reauthorize");
    assert!(h.library("b").await.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn connecting_requires_server_credentials_and_tracker_permission() {
    let mut h = Harness::new().await;
    h.app = reading::router(Providers::default()).with_state(AppState {
        db: h.db.clone(),
        noop_db: h.db.clone(),
    });
    let services = h.call("GET", "a", "/connections", Value::Null, 200).await;
    assert_eq!(services[0]["state"], "permission_required");
    assert_eq!(services[1]["state"], "unconfigured");
    h.call("PUT", "a", "/connections/anilist", json!({}), 503)
        .await;
    h.call("PUT", "a", "/connections/hardcover", json!({}), 503)
        .await;
    h.call("PUT", "a", "/connections/metron", json!({}), 400)
        .await;
    h.tick().await;
    assert!(h.server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn finishing_a_custom_subset_does_not_finish_the_linked_series() {
    let h = Harness::new().await;
    h.connect("a").await;
    h.tick().await;
    let list = h
        .call(
            "POST",
            "a",
            "/lists",
            json!({"name":"Moonlight favourites","request_id":"subset"}),
            201,
        )
        .await;
    let addition=h.call("POST","a","/entries",json!({
        "title":"Moonlight","format":"manga","unit":"chapter","request_id":"subset-chapters",
        "list_id":list["list"]["id"],"total":3
    }),201).await;
    let id = addition["entry"]["id"].as_str().unwrap();
    h.call(
        "PATCH",
        "a",
        &format!("/entries/{id}"),
        json!({
            "revision":1,"status":"complete","progress":3
        }),
        200,
    )
    .await;
    h.tick().await;
    let library = h.call("GET", "a", "", Value::Null, 200).await;
    assert_eq!(library["lists"][0]["entry_ids"], json!([id]));
    assert!(library["lists"][0]["next_id"].is_null());
    let remote = h.account.lock().unwrap();
    assert_eq!(remote.saves, 0);
    assert!(!remote.complete);
}

#[tokio::test]
async fn rejected_update_isolated_from_later_writes() {
    let h = Harness::new().await;
    h.account.lock().unwrap().scenario = Scenario::RejectFirst;
    h.connect("a").await;
    h.tick().await;
    for entry in h.library("a").await.as_array().unwrap() {
        let id = entry["id"].as_str().unwrap();
        h.call(
            "PATCH",
            "a",
            &format!("/entries/{id}"),
            json!({
                "revision":1,"status":"reading","progress":4
            }),
            200,
        )
        .await;
    }
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().saves, 1);
    assert_eq!(h.phase("a").await["conflicts"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_remote_edit_after_listing_is_not_overwritten() {
    let h = Harness::new().await;
    h.connect("a").await;
    h.tick().await;
    h.edit("reading", 5).await;
    h.account.lock().unwrap().scenario = Scenario::ConcurrentEdit;
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().saves, 0);
    assert_eq!(h.phase("a").await["conflicts"][0]["progress"], 9);
}

mod binding;

#[tokio::test]
async fn shared_access_cannot_manage_another_members_connections() {
    let h = Harness::new().await;
    let other = vault::test_session(&h.db, "b").await;
    for session in [None, Some(other)] {
        for (method, path, body) in [
            ("PUT", "anilist", json!({})),
            ("DELETE", "anilist", Value::Null),
            (
                "POST",
                "anilist/resolve",
                json!({"entry_id":"1","conflict_id":"2","choice":"local"}),
            ),
        ] {
            let mut request = Request::builder()
                .method(method)
                .uri(format!("/api/household-users/a/reading/connections/{path}"))
                .header("Content-Type", "application/json");
            if let Some(session) = &session {
                request = request.header("x-member-session", session);
            }
            let response = h
                .app
                .clone()
                .oneshot(request.body(Body::from(body.to_string())).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), 401);
        }
    }
    assert_eq!(h.phase("a").await["state"], "available");
}

#[tokio::test]
async fn rotation_changes_the_next_poll_and_legacy_disconnect_forgets_credentials() {
    let h = Harness::new().await;
    h.connect("a").await;
    for token in ["first", "second"] {
        let credential = vault::Credential {
            token: token.into(),
            refresh: None,
            username: None,
            expires_at: None,
        };
        vault::save(&h.db, "a", "anilist", &credential)
            .await
            .unwrap();
        h.tick().await;
        let requests = h.server.received_requests().await.unwrap();
        let request = requests.last().unwrap();
        assert_eq!(request.headers["authorization"], format!("Bearer {token}"));
    }
    sqlx::query("UPDATE integration_credentials SET ciphertext=randomblob(32)")
        .execute(&h.db)
        .await
        .unwrap();
    let before = h.server.received_requests().await.unwrap().len();
    h.tick().await;
    assert_eq!(h.phase("a").await["state"], "reauthorize");
    assert_eq!(h.server.received_requests().await.unwrap().len(), before);
    h.call("DELETE", "a", "/connections/anilist", Value::Null, 204)
        .await;
    assert!(vault::load(&h.db, "a", "anilist").await.unwrap().is_none());
    assert_eq!(h.library("a").await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn stale_observation_cannot_create_conflicts_after_reconnect() {
    let h = Harness::new().await;
    h.connect("a").await;
    h.tick().await;
    let generation: String = sqlx::query_scalar("SELECT generation FROM reading_connections")
        .fetch_one(&h.db)
        .await
        .unwrap();
    let local = h.library("a").await;
    let remote = h
        .providers
        .pull("a", "anilist")
        .await
        .unwrap()
        .entries
        .remove(0);
    h.call("DELETE", "a", "/connections/anilist", Value::Null, 204)
        .await;
    h.connect("a").await;
    h.tick().await;
    {
        let mut connection = h.db.acquire().await.unwrap();
        reconcile::conflict(
            &mut connection,
            local[0]["id"].as_str().unwrap(),
            local[0]["revision"].as_i64().unwrap(),
            &remote,
            &generation,
        )
        .await
        .unwrap();
    }
    assert_eq!(h.phase("a").await["conflicts"], json!([]));
}

#[tokio::test]
async fn testing_credentials_respects_durable_provider_limits() {
    let h = Harness::new().await;
    h.account.lock().unwrap().scenario = Scenario::Throttle;
    for owner in ["a", "b"] {
        assert!(
            h.providers
                .check_candidate(&h.db, owner, "anilist")
                .await
                .is_err()
        );
    }
    assert_eq!(h.server.received_requests().await.unwrap().len(), 1);
}
