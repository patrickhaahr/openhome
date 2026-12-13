use std::time::Duration;

use reqwest::Client;
use url::Url;

use super::bridge::{Bridge, Message};
use crate::error::Result;

#[derive(Debug, Clone)]
pub struct SwitchbotService {
    client: Client,
    base_url: String,
}

#[derive(Debug, Clone, Copy)]
pub enum LightCommand {
    On,
    Off,
}

impl LightCommand {
    const fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

impl SwitchbotService {
    pub fn new(base_url: &str) -> anyhow::Result<Self> {
        let base_url = base_url.trim_end_matches('/').to_string();
        let parsed_url = Url::parse(&base_url)?;
        if !matches!(parsed_url.scheme(), "http" | "https") || parsed_url.host().is_none() {
            anyhow::bail!("SwitchBot base URL must be an HTTP or HTTPS URL with a host");
        }

        let client = Client::builder().timeout(Duration::from_secs(10)).build()?;

        Ok(Self { client, base_url })
    }

    pub async fn send_light_command(&self, command: LightCommand) -> Result<Message> {
        let url = format!("{}/lights/{}", self.base_url, command.as_str());
        Bridge::Switchbot.send(self.client.post(url)).await
    }
}
