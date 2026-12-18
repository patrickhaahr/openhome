use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Unauthorized")]
    Unauthorized(String),
    #[error("Too many requests")]
    TooManyRequests(String),
    #[error("Not found")]
    NotFound(String),
    #[error("Conflict")]
    Conflict(String),
    #[error("Validation error")]
    Validation(String),
    #[error("Unprocessable entity")]
    Unprocessable(String),
    #[error("Service unavailable")]
    ServiceUnavailable(String),
    #[error("Internal server error")]
    Internal(#[from] anyhow::Error),
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error.into())
    }
}

#[derive(Serialize)]
struct ErrorResponse<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    error: &'a str,
    status: u16,
}

pub(crate) fn error_response(
    status: StatusCode,
    code: Option<&'static str>,
    error: &str,
) -> Response {
    let body = ErrorResponse {
        code,
        error,
        status: status.as_u16(),
    };
    (status, Json(body)).into_response()
}

pub(crate) fn destination_required(
    code: &'static str,
    error: &str,
    question: &str,
    choices: impl Serialize,
) -> Response {
    let status = StatusCode::CONFLICT;
    (
        status,
        Json(serde_json::json!({
            "code": code,
            "error": error,
            "question": question,
            "choices": choices,
            "status": status.as_u16(),
        })),
    )
        .into_response()
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg),
            Self::TooManyRequests(msg) => (StatusCode::TOO_MANY_REQUESTS, msg),
            Self::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
            Self::Conflict(msg) => (StatusCode::CONFLICT, msg),
            Self::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
            Self::Unprocessable(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg),
            Self::ServiceUnavailable(msg) => (StatusCode::SERVICE_UNAVAILABLE, msg),
            Self::Internal(err) => {
                tracing::error!(error = ?err, "Internal server error");
                return error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    None,
                    "An internal error occurred",
                );
            }
        };

        error_response(status, None, message)
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
