mod access;
mod anilist;
pub mod catalog;
mod hardcover;
mod transport;

use std::{collections::HashMap, sync::Arc};

use reqwest::Client;
use serde_json::Value;
use transport::graphql;

#[derive(Clone, Debug, PartialEq)]
pub struct Remote {
    pub media_id: String,
    pub title: String,
    pub format: String,
    pub unit: String,
    pub total: Option<i64>,
    pub status: String,
    pub progress: i64,
    pub context: Value,
}

pub(super) enum Target {
    Update(Remote),
    Create {
        media_id: i64,
        edition: Option<i64>,
        unit: String,
    },
}

#[derive(Debug)]
pub struct Library {
    pub account: String,
    pub entries: Vec<Remote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Auth,
    Permission,
    Retry(u64),
    Invalid,
}

const ANILIST: &str = "https://graphql.anilist.co";
const HARDCOVER: &str = "https://api.hardcover.app/v1/graphql";

#[derive(Clone, Default)]
pub struct Providers {
    tokens: Arc<HashMap<String, HashMap<String, String>>>,
    shared_metron: Option<String>,
    permission: bool,
    fixture: Option<String>,
}

impl Providers {
    #[must_use]
    pub fn from_env() -> Self {
        let tokens = std::env::var_os("READING_TOKENS_FILE")
            .and_then(|path| {
                let tokens = std::fs::read(path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice(&bytes).ok());
                if tokens.is_none() {
                    tracing::warn!("Could not read or parse READING_TOKENS_FILE");
                }
                tokens
            })
            .unwrap_or_default();
        Self {
            tokens: Arc::new(tokens),
            shared_metron: std::env::var("METRON_API_TOKEN").ok(),
            permission: std::env::var("ANILIST_TRACKER_APPROVED").as_deref() == Ok("true"),
            fixture: None,
        }
    }

    #[must_use]
    pub fn fixture(url: &str) -> Self {
        assert!(
            url.strip_prefix("http://127.0.0.1:")
                .is_some_and(|port| port.parse::<u16>().is_ok())
        );
        Self {
            fixture: Some(url.to_owned()),
            permission: true,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn fixture_base(&self) -> Option<&str> {
        self.fixture.as_deref()
    }

    #[must_use]
    pub fn interval(&self) -> i64 {
        if self.fixture.is_some() { 3 } else { 900 }
    }

    pub(super) fn credentials<'a>(
        &'a self,
        owner: &'a str,
        provider: &str,
    ) -> Result<(String, &'a str), Failure> {
        let endpoint = match provider {
            "anilist" if !self.permission => return Err(Failure::Permission),
            "anilist" => ANILIST,
            "hardcover" => HARDCOVER,
            "metron" => "https://metron.cloud/api/issue/",
            _ => return Err(Failure::Invalid),
        };
        let token = self.token(owner, provider).ok_or(Failure::Auth)?;
        let url = match self.fixture_base() {
            Some(base) if provider == "metron" => format!("{base}/metron/"),
            Some(base) => format!("{base}/{provider}"),
            None => endpoint.into(),
        };
        Ok((url, token))
    }

    pub fn configured(&self, owner: &str, provider: &str) -> Result<(), Failure> {
        self.credentials(owner, provider).map(|_| ())
    }

    pub async fn pull(&self, owner: &str, provider: &str) -> Result<Library, Failure> {
        let (url, token) = self.credentials(owner, provider)?;
        let client = client()?;
        match provider {
            "anilist" => anilist::pull(&client, &url, token).await,
            "hardcover" => hardcover::pull(&client, &url, token).await,
            _ => Err(Failure::Invalid),
        }
    }

    pub async fn current(
        &self,
        owner: &str,
        provider: &str,
        account: i64,
        remote: &Remote,
    ) -> Result<Option<Remote>, Failure> {
        let (url, token) = self.credentials(owner, provider)?;
        let client = client()?;
        match provider {
            "anilist" => anilist::current(&client, &url, token, account, remote).await,
            "hardcover" => hardcover::current(&client, &url, token, account, remote).await,
            _ => Err(Failure::Invalid),
        }
    }

    pub(super) async fn absent(
        &self,
        owner: &str,
        provider: &str,
        account: i64,
        media: i64,
    ) -> Result<bool, Failure> {
        let (url, token) = self.credentials(owner, provider)?;
        let client = client()?;
        match provider {
            "anilist" => anilist::absent(&client, &url, token, account, media).await,
            "hardcover" => hardcover::absent(&client, &url, token, account, media).await,
            _ => Err(Failure::Invalid),
        }
    }

    pub(super) async fn push(
        &self,
        owner: &str,
        provider: &str,
        target: &Target,
        status: &str,
        progress: i64,
    ) -> Result<(), Failure> {
        let (url, token) = self.credentials(owner, provider)?;
        let client = client()?;
        match (provider, target) {
            ("anilist", Target::Update(remote)) => {
                anilist::push(&client, &url, token, remote, status, progress).await
            }
            ("hardcover", Target::Update(remote)) => {
                hardcover::push(&client, &url, token, remote, status, progress).await
            }
            ("anilist", Target::Create { media_id, unit, .. }) => {
                anilist::save(
                    &client,
                    &url,
                    token,
                    anilist::Target::New(*media_id),
                    unit,
                    status,
                    progress,
                )
                .await
            }
            (
                "hardcover",
                Target::Create {
                    media_id, edition, ..
                },
            ) => hardcover::create(&client, &url, token, *media_id, *edition, status).await,
            _ => Err(Failure::Invalid),
        }
    }
}

fn client() -> Result<Client, Failure> {
    Client::builder()
        .retry(reqwest::retry::never())
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(crate::services::upstream::USER_AGENT)
        .build()
        .map_err(|_| Failure::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn anilist_requires_permission_even_with_a_token() {
        let providers = Providers {
            tokens: Arc::new(HashMap::from([(
                "alex".into(),
                HashMap::from([("anilist".into(), "fixture".into())]),
            )])),
            ..Providers::default()
        };
        assert_eq!(
            providers.pull("alex", "anilist").await.unwrap_err(),
            Failure::Permission
        );
        let approved = Providers {
            permission: true,
            ..providers
        };
        assert_eq!(approved.configured("sam", "anilist"), Err(Failure::Auth));
        assert_eq!(approved.configured("alex", "anilist"), Ok(()));
    }
}
