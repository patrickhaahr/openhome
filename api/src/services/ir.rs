use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use url::Url;

use super::bridge::{Bridge, Message};
use crate::error::Result;

#[derive(Debug, Clone)]
pub struct IrService {
    client: Client,
    base_url: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct IrStatusResponse {
    #[serde(default = "default_ready_message")]
    pub message: String,
    pub remotes: IrRemotesResponse,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct IrRemotesResponse {
    pub edifier: Vec<String>,
    pub lgtv: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum IrRemote {
    Edifier,
    LgTv,
}

impl IrRemote {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Edifier => "edifier",
            Self::LgTv => "lgtv",
        }
    }
}

impl IrService {
    pub fn new(base_url: &str) -> anyhow::Result<Self> {
        let base_url = base_url.trim_end_matches('/').to_string();
        Url::parse(&base_url)?;

        let client = Client::builder().timeout(Duration::from_secs(10)).build()?;

        Ok(Self { client, base_url })
    }

    pub async fn get_status(&self) -> Result<IrStatusResponse> {
        let url = format!("{}/remotes", self.base_url);
        Bridge::Infrared.send(self.client.get(url)).await
    }

    pub async fn send_command(&self, remote: IrRemote, command: &str) -> Result<Message> {
        let url = format!("{}/remotes/{}", self.base_url, remote.as_str());
        Bridge::Infrared
            .send(self.client.post(url).form(&[("command", command)]))
            .await
    }
}

fn default_ready_message() -> String {
    "IR remote ready".to_string()
}
