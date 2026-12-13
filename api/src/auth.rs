use std::sync::Arc;

use axum::{
    Router,
    extract::{Request, State},
    http::header,
    middleware::{self, Next},
    response::Response,
};
use subtle::ConstantTimeEq;

use crate::error::{AppError, Result};

pub fn protect(router: Router, key: &str) -> Router {
    router.layer(middleware::from_fn_with_state(
        Arc::<str>::from(key),
        require_key,
    ))
}

async fn require_key(State(key): State<Arc<str>>, req: Request, next: Next) -> Result<Response> {
    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));

    if bearer.is_some_and(|value| value.as_bytes().ct_eq(key.as_bytes()).into()) {
        return Ok(next.run(req).await);
    }
    tracing::warn!(
        provided_length = bearer.map_or(0, str::len),
        expected_length = key.len(),
        "Missing or invalid API key"
    );
    Err(AppError::Unauthorized("Missing or invalid API key".into()))
}
