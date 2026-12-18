use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, method, path},
};

use super::*;

fn apps(origin: &str) -> Applications {
    let client = || {
        Some(Client {
            client_id: "public".into(),
            client_secret: "private".into(),
        })
    };
    Applications {
        origin: origin.into(),
        anilist: client(),
        trakt: client(),
    }
}

async fn database() -> SqlitePool {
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
    db
}

fn session(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("x-member-session", token.parse().unwrap());
    headers
}

#[test]
fn website_and_api_are_distinct_and_tracker_needs_approval() {
    let providers = Providers::default();
    let config = || apps("https://openhome.example");
    assert!(config().flow("anilist", &providers).is_none());
    assert!(config().flow("unknown", &providers).is_none());
    let flow = config().flow("trakt", &providers).unwrap();
    assert_eq!(flow.authorize.as_str(), "https://trakt.tv/oauth/authorize");
    assert_eq!(flow.token, "https://api.trakt.tv/oauth/token");
    assert_eq!(
        flow.redirect_uri,
        "https://openhome.example/settings/integrations/callback/trakt"
    );
    for origin in [
        "http://localhost:3000",
        "http://openhome.example",
        "https://user@openhome.example",
        "https://openhome.example/path",
        "https://openhome.example?redirect=elsewhere",
    ] {
        assert!(apps(origin).flow("trakt", &providers).is_none());
    }
}

async fn authorize(db: &SqlitePool, flow: Flow<'_>, headers: &HeaderMap) -> String {
    let url = flow.begin(db, "a", headers).await.unwrap();
    assert!(!url.contains("private"));
    Url::parse(&url)
        .unwrap()
        .query_pairs()
        .find_map(|(name, value)| (name == "state").then(|| value.into_owned()))
        .unwrap()
}

#[tokio::test]
async fn state_is_single_use_and_bound_to_owner_session_client_and_provider() {
    let db = database().await;
    let providers = Providers::fixture("http://127.0.0.1:1234");
    let config = || apps("http://localhost:3000");
    let flow = || config().flow("trakt", &providers).unwrap();
    let headers = session("first");
    let first = authorize(&db, flow(), &headers).await;
    let state = authorize(&db, flow(), &headers).await;
    assert_ne!(first, state);
    assert!(flow().consume(&db, "a", &headers, &first).await.is_err());
    assert!(flow().consume(&db, "b", &headers, &state).await.is_err());
    assert!(
        flow()
            .consume(&db, "a", &session("other"), &state)
            .await
            .is_err()
    );
    assert!(
        config()
            .flow("anilist", &providers)
            .unwrap()
            .consume(&db, "a", &headers, &state)
            .await
            .is_err()
    );
    let mut rotated = flow();
    rotated.client.client_id = "other".into();
    assert!(rotated.consume(&db, "a", &headers, &state).await.is_err());
    let (a, b) = (flow(), flow());
    let (a, b) = tokio::join!(
        a.consume(&db, "a", &headers, &state),
        b.consume(&db, "a", &headers, &state)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    let state = authorize(&db, flow(), &headers).await;
    sqlx::query("UPDATE integration_oauth_states SET expires_at=unixepoch()")
        .execute(&db)
        .await
        .unwrap();
    assert!(flow().consume(&db, "a", &headers, &state).await.is_err());
    let state = authorize(&db, flow(), &headers).await;
    invalidate(&db, "a", "trakt").await.unwrap();
    assert!(flow().consume(&db, "a", &headers, &state).await.is_err());
}

#[tokio::test]
async fn anilist_exchange_and_trakt_rotation_honor_provider_lifetimes() {
    let db = database().await;
    let server = MockServer::start().await;
    let providers = Providers::fixture(&server.uri());
    for provider in ["anilist", "trakt"] {
        let flow = apps("http://127.0.0.1:3000")
            .flow(provider, &providers)
            .unwrap();
        let issued = Utc::now().timestamp() - 150;
        let mut body = json!({
            "client_id":"public", "client_secret":"private",
            "redirect_uri":format!("http://127.0.0.1:3000/settings/integrations/callback/{provider}"),
        });
        let mut reply = json!({"access_token":"new","expires_in":900,"created_at":issued});
        let grant = if provider == "anilist" {
            body["grant_type"] = json!("authorization_code");
            body["code"] = json!("auth");
            Grant::AuthorizationCode { code: "auth" }
        } else {
            body["grant_type"] = json!("refresh_token");
            body["refresh_token"] = json!("old");
            reply["refresh_token"] = json!("rotated");
            Grant::RefreshToken {
                refresh_token: "old",
            }
        };
        Mock::given(method("POST"))
            .and(path(format!("/{provider}/oauth/token")))
            .and(body_json(body))
            .respond_with(ResponseTemplate::new(200).set_body_json(reply))
            .expect(1)
            .mount(&server)
            .await;
        let credential = flow.exchange(&db, grant).await.unwrap();
        assert_eq!(credential.token, "new");
        assert_eq!(credential.expires_at, Some(issued + 900));
        assert_eq!(
            credential.refresh.as_deref(),
            (provider == "trakt").then_some("rotated")
        );
    }
}

#[tokio::test]
async fn throttled_exchange_stays_paused_and_never_relays_error_details() {
    let db = database().await;
    let server = MockServer::start().await;
    let providers = Providers::fixture(&server.uri());
    Mock::given(path("/trakt/oauth/token"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "600")
                .set_body_string("private"),
        )
        .expect(1)
        .mount(&server)
        .await;
    for _ in 0..2 {
        let flow = apps("http://localhost").flow("trakt", &providers).unwrap();
        let outcome = flow
            .exchange(&db, Grant::AuthorizationCode { code: "auth" })
            .await;
        assert!(
            matches!(outcome,Err(AppError::ServiceUnavailable(msg)) if !msg.contains("private"))
        );
    }
    let delay: i64 =
        sqlx::query_scalar("SELECT retry_at-unixepoch() FROM integration_oauth_limits")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!((590..=600).contains(&delay));
}

#[tokio::test]
async fn simultaneous_syncs_rotate_the_same_refresh_token_only_once() {
    let db = database().await;
    let server = MockServer::start().await;
    let providers = Providers::fixture(&server.uri());
    let flow = apps("http://localhost").flow("trakt", &providers).unwrap();
    vault::test_session(&db, "a").await;
    vault::save(
        &db,
        "a",
        "trakt",
        &Credential {
            token: "expired".into(),
            username: None,
            refresh: Some("initial".into()),
            expires_at: Some(0),
        },
    )
    .await
    .unwrap();
    Mock::given(path("/trakt/oauth/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token":"current","refresh_token":"rotated","expires_in":86400
        })))
        .expect(1)
        .mount(&server)
        .await;
    let (a, b) = tokio::join!(flow.access_token(&db, "a"), flow.access_token(&db, "a"));
    assert_eq!(a.unwrap(), "current");
    assert_eq!(b.unwrap(), "current");
    let stored = vault::load(&db, "a", "trakt").await.unwrap().unwrap();
    assert_eq!(stored.refresh.as_deref(), Some("rotated"));
    assert!(matches!(
        flow.access_token(&db, "b").await,
        Err(AppError::Unauthorized(_))
    ));
}
