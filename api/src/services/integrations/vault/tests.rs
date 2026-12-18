use axum::http::HeaderMap;
use sha2::{Digest, Sha256};

use super::*;

async fn database() -> SqlitePool {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO household_users VALUES ('owner','Alex'), ('other','Robin'), ('locked','Sam'), ('rotation','Rae'), ('short','Kim')",
    )
    .execute(&db)
    .await
    .unwrap();
    db
}

fn credential() -> Credential {
    Credential {
        token: "secret-access-token".to_owned(),
        username: Some("example".to_owned()),
        refresh: Some("secret-refresh-token".to_owned()),
        expires_at: Some(1_800_000_000),
    }
}

async fn ciphertext(db: &SqlitePool) -> Vec<u8> {
    sqlx::query_scalar("SELECT ciphertext FROM integration_credentials WHERE owner_id='owner'")
        .fetch_one(db)
        .await
        .unwrap()
}

#[tokio::test]
async fn credentials_are_authenticated_per_member_and_provider() {
    let db = database().await;
    test_session(&db, "owner").await;
    let data = credential();
    save(&db, "owner", "trakt", &data).await.unwrap();
    let first = ciphertext(&db).await;
    assert!(!String::from_utf8_lossy(&first).contains("secret-"));
    save(&db, "owner", "trakt", &data).await.unwrap();
    let mut second = ciphertext(&db).await;
    assert_ne!(first, second);
    let restored = load(&db, "owner", "trakt").await.unwrap().unwrap();
    assert_eq!(restored.token, data.token);
    assert_eq!(restored.refresh, data.refresh);
    assert_eq!(restored.expires_at, data.expires_at);
    let keys = Keys::read().unwrap();
    assert!(keys.decrypt(&db, "other", "trakt", &second).await.is_err());
    assert!(
        keys.decrypt(&db, "owner", "anilist", &second)
            .await
            .is_err()
    );
    second[15] ^= 1;
    assert!(keys.decrypt(&db, "owner", "trakt", &second).await.is_err());
    assert!(keys.decrypt(&db, "owner", "trakt", &[1]).await.is_err());
    remove(&db, "owner", "trakt").await.unwrap();
    assert!(load(&db, "owner", "trakt").await.unwrap().is_none());
}

#[tokio::test]
async fn retiring_keys_rewrap_credentials_without_resurrecting_a_disconnected_account() {
    let db = database().await;
    let previous = STANDARD.encode([4; 32]);
    let next = STANDARD.encode([5; 32]);
    let previous_keys = Keys::parse(vec![previous.clone()]).unwrap();
    let rotating_keys = Keys::parse(vec![next.clone(), previous]).unwrap();
    let next_keys = Keys::parse(vec![next]).unwrap();
    let data = credential();
    let original = previous_keys.seal("owner", "trakt", &data).unwrap();
    sqlx::query("INSERT INTO integration_credentials VALUES('owner','trakt',?)")
        .bind(&original)
        .execute(&db)
        .await
        .unwrap();
    assert!(
        next_keys
            .decrypt(&db, "owner", "trakt", &original)
            .await
            .is_err()
    );
    rotating_keys
        .decrypt(&db, "owner", "trakt", &original)
        .await
        .unwrap();
    let rotated = ciphertext(&db).await;
    assert!(
        previous_keys
            .decrypt(&db, "owner", "trakt", &rotated)
            .await
            .is_err()
    );
    assert_eq!(
        next_keys
            .decrypt(&db, "owner", "trakt", &rotated)
            .await
            .unwrap()
            .token,
        data.token
    );
    remove(&db, "owner", "trakt").await.unwrap();
    rotating_keys
        .decrypt(&db, "owner", "trakt", &original)
        .await
        .unwrap();
    assert!(load(&db, "owner", "trakt").await.unwrap().is_none());
    assert!(Keys::parse(vec![]).is_err());
    assert!(Keys::parse(vec![STANDARD.encode([4; 12])]).is_err());
}

#[tokio::test]
async fn member_sessions_require_the_verified_owner_and_expire_on_rotation_or_timeout() {
    let db = database().await;
    let session = test_session(&db, "rotation").await;
    test_session(&db, "other").await;
    let mut headers = HeaderMap::new();
    assert!(require(&db, "rotation", &headers).await.is_err());
    headers.insert("x-member-session", session.parse().unwrap());
    require(&db, "rotation", &headers).await.unwrap();
    assert!(require(&db, "other", &headers).await.is_err());
    let second = test_session(&db, "rotation").await;
    lock(&db, "rotation", &headers).await.unwrap();
    assert!(require(&db, "rotation", &headers).await.is_err());
    headers.insert("x-member-session", second.parse().unwrap());
    require(&db, "rotation", &headers).await.unwrap();
    sessions::TEST_MEMBERS.lock().unwrap().insert(
        "rotation".to_owned(),
        format!(
            "{:x}",
            Sha256::digest("replacement-credential-for-testing-only")
        ),
    );
    assert!(require(&db, "rotation", &headers).await.is_err());
    let replacement = verify(&db, "rotation", "replacement-credential-for-testing-only")
        .await
        .unwrap();
    headers.insert("x-member-session", replacement.parse().unwrap());
    require(&db, "rotation", &headers).await.unwrap();
    sqlx::query("UPDATE integration_sessions SET expires_at=unixepoch()")
        .execute(&db)
        .await
        .unwrap();
    assert!(require(&db, "rotation", &headers).await.is_err());
}

#[tokio::test]
async fn repeated_bad_codes_throttle_only_incorrect_attempts() {
    use axum::{http::StatusCode, response::IntoResponse};

    let db = database().await;
    test_session(&db, "locked").await;
    for _ in 0..5 {
        let error = verify(&db, "locked", "wrong").await.unwrap_err();
        assert_eq!(error.into_response().status(), StatusCode::UNAUTHORIZED);
    }
    let error = verify(&db, "locked", "wrong-again").await.unwrap_err();
    assert_eq!(
        error.into_response().status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    test_session(&db, "other").await;
    test_session(&db, "locked").await;
    for _ in 0..5 {
        assert!(verify(&db, "locked", "wrong").await.is_err());
    }
    sqlx::query("UPDATE integration_attempts SET reset_at=unixepoch()")
        .execute(&db)
        .await
        .unwrap();
    let error = verify(&db, "locked", "wrong").await.unwrap_err();
    assert_eq!(error.into_response().status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_short_provisioned_code_cannot_unlock_settings() {
    let db = database().await;
    sessions::TEST_MEMBERS
        .lock()
        .unwrap()
        .insert("short".to_owned(), format!("{:x}", Sha256::digest("1234")));
    assert!(matches!(
        verify(&db, "short", "1234").await,
        Err(AppError::Unauthorized(_))
    ));
}

#[tokio::test]
async fn withdrawing_a_member_blocks_saved_credentials_without_falling_back_to_the_server() {
    use crate::services::reading::providers::Providers;

    let db = database().await;
    let owner = "withdrawn";
    sqlx::query("INSERT INTO household_users VALUES ('withdrawn','Lee')")
        .execute(&db)
        .await
        .unwrap();
    test_session(&db, owner).await;
    let value = credential();
    for provider in ["hardcover", "trakt"] {
        save(&db, owner, provider, &value).await.unwrap();
    }
    sessions::TEST_MEMBERS.lock().unwrap().remove(owner);
    for provider in ["hardcover", "trakt"] {
        assert!(load(&db, owner, provider).await.is_err());
        assert!(save(&db, owner, provider, &value).await.is_err());
    }
    let providers = Providers::fixture("http://127.0.0.1:1234")
        .resolved(&db, owner)
        .await;
    assert!(providers.configured(owner, "hardcover").is_err());
    assert!(providers.configured(owner, "anilist").is_ok());
    test_session(&db, owner).await;
    assert_eq!(
        load(&db, owner, "hardcover").await.unwrap().unwrap().token,
        value.token
    );
}
