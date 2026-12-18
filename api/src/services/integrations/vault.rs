mod sessions;
#[cfg(test)]
mod tests;

use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sqlx::SqlitePool;

use crate::error::{AppError, Result};

pub use sessions::{lock, require, verify};
#[cfg(test)]
pub(crate) use sessions::{test_code, test_session};

#[derive(Clone, Serialize, Deserialize)]
pub struct Credential {
    pub token: String,
    pub username: Option<String>,
    pub refresh: Option<String>,
    pub expires_at: Option<i64>,
}

fn unavailable() -> AppError {
    AppError::ServiceUnavailable("Integration credentials are unavailable".into())
}

pub(super) fn config<T: DeserializeOwned>(name: &str) -> Option<T> {
    let path = std::env::var_os(name)?;
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| unavailable())?;
    Ok(bytes)
}

#[must_use]
pub fn ready(owner: &str) -> bool {
    sessions::member(owner).is_some() && Keys::read().is_ok()
}

struct Keys {
    active: LessSafeKey,
    retiring: Vec<LessSafeKey>,
}

impl Keys {
    fn read() -> Result<Self> {
        #[cfg(test)]
        if std::env::var_os("INTEGRATIONS_KEY_FILE").is_none() {
            return Self::parse(vec![STANDARD.encode([1; 32])]);
        }
        Self::parse(config("INTEGRATIONS_KEY_FILE").ok_or_else(unavailable)?)
    }

    fn parse(encoded: Vec<String>) -> Result<Self> {
        let mut keys = encoded.into_iter().map(|value| {
            let bytes = STANDARD.decode(value).map_err(|_| unavailable())?;
            UnboundKey::new(&AES_256_GCM, &bytes)
                .map(LessSafeKey::new)
                .map_err(|_| unavailable())
        });
        Ok(Self {
            active: keys.next().ok_or_else(unavailable)??,
            retiring: keys.collect::<Result<_>>()?,
        })
    }

    fn seal(&self, owner: &str, provider: &str, credential: &Credential) -> Result<Vec<u8>> {
        let nonce = random::<12>()?;
        let mut data = serde_json::to_vec(credential).map_err(|_| unavailable())?;
        self.active
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                context(owner, provider)?,
                &mut data,
            )
            .map_err(|_| unavailable())?;
        Ok([nonce.as_slice(), &data].concat())
    }

    async fn decrypt(
        &self,
        db: &SqlitePool,
        owner: &str,
        provider: &str,
        ciphertext: &[u8],
    ) -> Result<Credential> {
        let (nonce, data) = ciphertext
            .split_first_chunk::<12>()
            .ok_or_else(unavailable)?;
        for (index, key) in std::iter::once(&self.active)
            .chain(&self.retiring)
            .enumerate()
        {
            let mut buffer = data.to_vec();
            if let Ok(plain) = key.open_in_place(
                Nonce::assume_unique_for_key(*nonce),
                context(owner, provider)?,
                &mut buffer,
            ) {
                let credential = serde_json::from_slice(plain).map_err(|_| unavailable())?;
                if index > 0 {
                    sqlx::query("UPDATE integration_credentials SET ciphertext=? WHERE owner_id=? AND provider=? AND ciphertext=?")
                        .bind(self.seal(owner, provider, &credential)?)
                        .bind(owner).bind(provider).bind(ciphertext).execute(db).await?;
                }
                return Ok(credential);
            }
        }
        Err(unavailable())
    }
}

fn context(owner: &str, provider: &str) -> Result<Aad<Vec<u8>>> {
    serde_json::to_vec(&("integration-v1", owner, provider))
        .map(Aad::from)
        .map_err(|_| unavailable())
}

pub async fn load(db: &SqlitePool, owner: &str, provider: &str) -> Result<Option<Credential>> {
    let ciphertext: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT ciphertext FROM integration_credentials WHERE owner_id=? AND provider=?",
    )
    .bind(owner)
    .bind(provider)
    .fetch_optional(db)
    .await?;
    match ciphertext {
        Some(_) if sessions::member(owner).is_none() => Err(unavailable()),
        Some(data) => Keys::read()?
            .decrypt(db, owner, provider, &data)
            .await
            .map(Some),
        None => Ok(None),
    }
}

pub async fn save(
    db: &SqlitePool,
    owner: &str,
    provider: &str,
    credential: &Credential,
) -> Result<()> {
    sessions::member(owner).ok_or_else(unavailable)?;
    sqlx::query(
        "INSERT INTO integration_credentials(owner_id, provider, ciphertext) VALUES(?,?,?)
         ON CONFLICT(owner_id, provider) DO UPDATE SET ciphertext=excluded.ciphertext",
    )
    .bind(owner)
    .bind(provider)
    .bind(Keys::read()?.seal(owner, provider, credential)?)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove(db: &SqlitePool, owner: &str, provider: &str) -> Result<()> {
    sqlx::query("DELETE FROM integration_credentials WHERE owner_id=? AND provider=?")
        .bind(owner)
        .bind(provider)
        .execute(db)
        .await?;
    Ok(())
}
