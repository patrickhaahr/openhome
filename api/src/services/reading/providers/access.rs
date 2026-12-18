use super::{Failure, Providers, client, graphql};
use crate::{
    error::{AppError, Result},
    services::integrations::vault::{self, Credential},
};
use serde_json::json;
use sqlx::SqlitePool;
use std::sync::Arc;

impl Providers {
    #[must_use]
    pub fn approved(&self) -> bool {
        self.permission
    }

    #[must_use]
    pub fn has_server_token(&self, owner: &str, provider: &str) -> bool {
        matches!(provider, "anilist" | "hardcover" | "metron")
            && self.token(owner, provider).is_some()
    }

    pub(super) fn token<'a>(&'a self, owner: &'a str, provider: &str) -> Option<&'a str> {
        let token = self
            .tokens
            .get(owner)
            .and_then(|row| row.get(provider))
            .map(String::as_str)
            .or_else(|| {
                if self.fixture.is_some() {
                    Some(if provider == "metron" {
                        "fixture"
                    } else {
                        owner
                    })
                } else if provider == "metron" {
                    self.shared_metron.as_deref()
                } else {
                    None
                }
            })?
            .trim();
        let token = token.strip_prefix("Bearer ").unwrap_or(token).trim();
        (!token.is_empty()).then_some(token)
    }

    fn set(&mut self, owner: &str, provider: &str, credential: Option<&Credential>) {
        let token = credential
            .filter(|c| {
                c.expires_at
                    .is_none_or(|expiry| expiry > chrono::Utc::now().timestamp())
            })
            .map(|c| c.token.clone())
            .unwrap_or_default();
        Arc::make_mut(&mut self.tokens)
            .entry(owner.into())
            .or_default()
            .insert(provider.into(), token);
    }

    #[must_use]
    pub fn with_credential(&self, owner: &str, provider: &str, credential: &Credential) -> Self {
        let mut candidate = self.clone();
        candidate.set(owner, provider, Some(credential));
        candidate
    }

    pub async fn resolved(&self, db: &SqlitePool, owner: &str) -> Self {
        self.for_services(db, owner, &["metron", "hardcover", "anilist"])
            .await
    }

    pub(crate) async fn for_services(
        &self,
        db: &SqlitePool,
        owner: &str,
        services: &[&str],
    ) -> Self {
        let mut providers = self.clone();
        for provider in services {
            match vault::load(db, owner, provider).await {
                Ok(None) => (),
                Ok(Some(credential)) => providers.set(owner, provider, Some(&credential)),
                Err(_) => providers.set(owner, provider, None),
            }
        }
        providers
    }

    pub async fn check_candidate(
        &self,
        db: &SqlitePool,
        owner: &str,
        provider: &str,
    ) -> Result<Option<i64>> {
        let catalog = crate::services::reading::catalog::Catalog {
            db,
            owner,
            provider,
            providers: self,
        };
        catalog.ready().await?;
        let Some(id) = catalog.response(self.probe(owner, provider).await).await? else {
            return Ok(None);
        };
        let used: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM reading_connections
                           WHERE provider=? AND account=? AND owner_id<>?)",
        )
        .bind(provider)
        .bind(id.to_string())
        .bind(owner)
        .fetch_one(db)
        .await?;
        if used {
            Err(AppError::Conflict(
                "Another member is already using this account".into(),
            ))
        } else {
            Ok(Some(id))
        }
    }

    async fn probe(
        &self,
        owner: &str,
        provider: &str,
    ) -> std::result::Result<Option<i64>, Failure> {
        if provider == "metron" {
            return self.search(owner, provider, "OpenHome").await.map(|_| None);
        }
        let (url, token) = self.credentials(owner, provider)?;
        let (query, pointer) = match provider {
            "anilist" => ("query { Viewer { id } }", "/Viewer/id"),
            "hardcover" => ("query { me { id } }", "/me/0/id"),
            _ => return Err(Failure::Invalid),
        };
        let data = graphql(&client()?, &url, token, query, json!({})).await?;
        data.pointer(pointer)
            .and_then(serde_json::Value::as_i64)
            .filter(|id| *id > 0)
            .map(Some)
            .ok_or(Failure::Auth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, path},
    };

    #[tokio::test]
    async fn a_candidate_only_overrides_one_member_and_expiry_blocks_server_fallback() {
        let server = MockServer::start().await;
        Mock::given(path("/hardcover"))
            .and(header("Authorization", "Bearer candidate"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"data":{"me":[{"id":12}]}})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let base = Providers::fixture(&server.uri());
        let mut candidate = Credential {
            token: "candidate".into(),
            refresh: None,
            username: None,
            expires_at: None,
        };
        let providers = base.with_credential("a", "hardcover", &candidate);
        assert_eq!(providers.probe("a", "hardcover").await.unwrap(), Some(12));
        assert_eq!(providers.token("b", "hardcover"), Some("b"));
        assert_eq!(providers.token("a", "anilist"), Some("a"));
        assert_eq!(base.token("a", "hardcover"), Some("a"));
        candidate.expires_at = Some(0);
        let expired = providers.with_credential("a", "hardcover", &candidate);
        assert!(expired.probe("a", "hardcover").await.is_err());
    }
}
