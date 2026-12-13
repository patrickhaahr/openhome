use chrono::{DateTime, Utc};
use reqwest::Response;

pub(crate) const USER_AGENT: &str = concat!(
    "OpenHome/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/patrickhaahr/openhome)"
);

pub(crate) enum BodyError {
    TooLarge,
    Read(reqwest::Error),
}

pub(crate) async fn bounded_body(
    mut response: Response,
    limit: usize,
) -> Result<Vec<u8>, BodyError> {
    let length = response.content_length().unwrap_or_default();
    if length > limit as u64 {
        return Err(BodyError::TooLarge);
    }
    let mut body = Vec::with_capacity(length as usize);
    while let Some(chunk) = response.chunk().await.map_err(BodyError::Read)? {
        if chunk.len() > limit - body.len() {
            return Err(BodyError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[derive(Default)]
pub(super) enum RefreshSchedule {
    #[default]
    Unattempted,
    Scheduled(DateTime<Utc>),
    Backoff(DateTime<Utc>),
}

impl RefreshSchedule {
    pub(super) fn is_due(&self, now: DateTime<Utc>) -> bool {
        match self {
            Self::Unattempted => true,
            Self::Scheduled(at) | Self::Backoff(at) => now >= *at,
        }
    }
}
