use std::time::Duration;

use base64::Engine;
use reqwest::Client;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct AdguardService {
    client: Client,
    base_url: String,
}

impl AdguardService {
    pub fn new(
        host: &str,
        username: &str,
        password: &str,
        insecure_tls: bool,
    ) -> anyhow::Result<Self> {
        let credentials =
            base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"));
        let mut auth = HeaderValue::from_str(&format!("Basic {credentials}"))?;
        auth.set_sensitive(true);
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, auth);
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .default_headers(headers)
            .danger_accept_invalid_certs(insecure_tls)
            .build()?;
        let base_url = host.trim_end_matches('/').to_string();
        Ok(Self { client, base_url })
    }

    pub async fn get_status(&self) -> crate::error::Result<AdguardStatusResponse> {
        let url = format!("{}/control/status", self.base_url);
        let response = checked(self.client.get(url).send().await)?;
        Ok(response.json().await.map_err(anyhow::Error::from)?)
    }

    pub async fn set_protection(
        &self,
        enabled: bool,
        duration_ms: Option<u64>,
    ) -> crate::error::Result<AdguardStatusResponse> {
        let url = format!("{}/control/protection", self.base_url);
        let mut body = serde_json::json!({
            "enabled": enabled
        });
        if let Some(duration) = duration_ms {
            body["duration"] = duration.into();
        }

        checked(self.client.post(url).json(&body).send().await)?;
        self.get_status().await
    }
}

fn checked(
    response: reqwest::Result<reqwest::Response>,
) -> crate::error::Result<reqwest::Response> {
    let response = response.map_err(anyhow::Error::from)?;
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 | 403 => Err(crate::error::AppError::ServiceUnavailable(
            "AdGuard rejected the configured credentials".into(),
        )),
        code => Err(anyhow::anyhow!("AdGuard returned status {code}").into()),
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AdguardStatusResponse {
    pub protection_enabled: bool,
    pub protection_disabled_duration: i64,
    pub protection_disabled_until: Option<String>,
    pub version: String,
    pub running: bool,
}
