use reqwest::{RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::error::{AppError, Result};

#[derive(Deserialize, Serialize)]
pub struct Message {
    pub message: String,
}

#[derive(Deserialize)]
struct Failure {
    error: String,
}

#[derive(Clone, Copy)]
pub(super) enum Bridge {
    Infrared,
    Switchbot,
}

impl Bridge {
    pub async fn send<T: DeserializeOwned>(self, request: RequestBuilder) -> Result<T> {
        let name = match self {
            Self::Infrared => "IR device",
            Self::Switchbot => "SwitchBot",
        };
        let unavailable = |error: reqwest::Error| {
            AppError::ServiceUnavailable(if error.is_connect() || error.is_timeout() {
                error.to_string()
            } else {
                format!("Failed to contact {name}: {error}")
            })
        };
        let response = request.send().await.map_err(unavailable)?;
        let status = response.status();
        if status.is_success() {
            return response.json().await.map_err(unavailable);
        }
        let body = response.text().await.unwrap_or_default();
        let message = serde_json::from_str::<Failure>(&body)
            .map(|failure| failure.error)
            .unwrap_or(body);
        Err(match (self, status) {
            (Self::Infrared, StatusCode::BAD_REQUEST) => AppError::Validation(message),
            (Self::Infrared, StatusCode::NOT_FOUND) => AppError::NotFound(message),
            (
                _,
                StatusCode::SERVICE_UNAVAILABLE
                | StatusCode::BAD_GATEWAY
                | StatusCode::GATEWAY_TIMEOUT,
            ) => AppError::ServiceUnavailable(message),
            _ => AppError::Internal(anyhow::anyhow!("{name} returned status {status}")),
        })
    }
}
