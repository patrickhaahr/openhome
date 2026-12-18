use std::collections::HashMap;

use axum::http::HeaderMap;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use subtle::ConstantTimeEq;

use super::{config, random};
use crate::error::{AppError, Result};

fn denied() -> AppError {
    AppError::Unauthorized("Verify this household member to manage integrations".into())
}

pub(super) fn member(owner: &str) -> Option<String> {
    #[cfg(test)]
    if let Some(digest) = TEST_MEMBERS.lock().unwrap().get(owner) {
        return Some(digest.clone());
    }
    let members: HashMap<String, String> = config("INTEGRATIONS_MEMBERS_FILE")?;
    let digest = members.get(owner)?;
    (digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| digest.to_ascii_lowercase())
}

fn session_digest(session: &str, member_digest: &str) -> Vec<u8> {
    Sha256::new()
        .chain_update(session)
        .chain_update(member_digest)
        .finalize()
        .to_vec()
}

pub async fn verify(db: &SqlitePool, owner: &str, code: &str) -> Result<String> {
    let digest = member(owner).ok_or_else(denied)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM household_users WHERE id=?)")
            .bind(owner)
            .fetch_one(&mut *tx)
            .await?;
    if !exists {
        return Err(denied());
    }
    let candidate = format!("{:x}", Sha256::digest(code));
    if code.len() < 32
        || !code.bytes().all(|byte| byte.is_ascii_graphic())
        || !bool::from(digest.as_bytes().ct_eq(candidate.as_bytes()))
    {
        let attempt = sqlx::query(
            "INSERT INTO integration_attempts(owner_id, failures, reset_at) VALUES(?,1,unixepoch()+300)
             ON CONFLICT(owner_id) DO UPDATE SET
             failures=CASE WHEN reset_at<=unixepoch() THEN 1 ELSE failures+1 END,
             reset_at=CASE WHEN reset_at<=unixepoch() THEN excluded.reset_at ELSE reset_at END
             WHERE failures<5 OR reset_at<=unixepoch()",
        )
        .bind(owner).execute(&mut *tx).await?;
        tx.commit().await?;
        return Err(if attempt.rows_affected() == 0 {
            AppError::TooManyRequests("Too many incorrect verification attempts. Check your code or try again in five minutes.".into())
        } else {
            denied()
        });
    }
    let session = URL_SAFE_NO_PAD.encode(random::<32>()?);
    sqlx::query("DELETE FROM integration_attempts WHERE owner_id=?")
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM integration_sessions WHERE expires_at<=unixepoch()")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO integration_sessions(owner_id, digest, expires_at) VALUES(?,?,unixepoch()+900)",
    ).bind(owner).bind(session_digest(&session, &digest)).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(session)
}

fn current(owner: &str, headers: &HeaderMap) -> Result<Vec<u8>> {
    let session = headers
        .get("x-member-session")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(denied)?;
    let digest = member(owner).ok_or_else(denied)?;
    Ok(session_digest(session, &digest))
}

pub async fn lock(db: &SqlitePool, owner: &str, headers: &HeaderMap) -> Result<()> {
    sqlx::query("DELETE FROM integration_sessions WHERE owner_id=? AND digest=?")
        .bind(owner)
        .bind(current(owner, headers)?)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn require(db: &SqlitePool, owner: &str, headers: &HeaderMap) -> Result<()> {
    let valid: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM integration_sessions WHERE owner_id=? AND digest=? AND expires_at>unixepoch())",
    ).bind(owner).bind(current(owner, headers)?).fetch_one(db).await?;
    if valid { Ok(()) } else { Err(denied()) }
}

#[cfg(test)]
pub(super) static TEST_MEMBERS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, String>>> =
    std::sync::LazyLock::new(std::sync::Mutex::default);

#[cfg(test)]
pub(crate) fn test_code(owner: &str) -> String {
    format!("fixture-{owner}-member-verification-code-only")
}

#[cfg(test)]
pub(crate) async fn test_session(db: &SqlitePool, owner: &str) -> String {
    let code = test_code(owner);
    TEST_MEMBERS
        .lock()
        .unwrap()
        .insert(owner.into(), format!("{:x}", Sha256::digest(&code)));
    verify(db, owner, &code).await.unwrap()
}
