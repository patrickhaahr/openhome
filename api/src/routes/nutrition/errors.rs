use crate::error::{AppError, error_response};
use crate::services::nutrition::food_database::{FoodError, Unavailable};
use crate::services::nutrition::goals::GoalError;
use crate::services::nutrition::meal_logs::MealLogError;
use crate::services::nutrition::meal_photos::PhotoError;
use crate::services::nutrition::meals::MealError;
use crate::services::nutrition::open_food_facts::ProviderError;
use crate::services::nutrition::products::ProductError;
use crate::services::nutrition::supplements::SupplementError;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

impl IntoResponse for GoalError {
    fn into_response(self) -> Response {
        match self {
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}

impl IntoResponse for MealLogError {
    fn into_response(self) -> Response {
        match self {
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::NotFound(message) => AppError::NotFound(message).into_response(),
            Self::Conflict(message) => AppError::Conflict(message).into_response(),
            Self::ProductNeedsRelink(message) => {
                error_response(StatusCode::CONFLICT, Some("product_needs_relink"), &message)
            }
            Self::Food(error) => error.into_response(),
            Self::Photo(error) => error.into_response(),
            Self::Meal(error) => error.into_response(),
            Self::Supplement(error) => error.into_response(),
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}

impl IntoResponse for MealError {
    fn into_response(self) -> Response {
        match self {
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::NotFound(message) => AppError::NotFound(message).into_response(),
            Self::Conflict(message) => AppError::Conflict(message).into_response(),
            Self::NeedsUpdate(message) => {
                error_response(StatusCode::CONFLICT, Some("meal_needs_update"), &message)
            }
            Self::Food(error) => error.into_response(),
            Self::Supplement(error) => error.into_response(),
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}

impl IntoResponse for SupplementError {
    fn into_response(self) -> Response {
        match self {
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::NotFound(message) => AppError::NotFound(message).into_response(),
            Self::Conflict(message) => AppError::Conflict(message).into_response(),
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}

impl IntoResponse for ProductError {
    fn into_response(self) -> Response {
        match self {
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::NotFound(_) => error_response(
                StatusCode::NOT_FOUND,
                Some("product_not_found"),
                &format!(
                    "{self}; log the closest Food by food_id instead, with estimates for \
                     values the package label gives"
                ),
            ),
            Self::Conflict(message) => AppError::Conflict(message).into_response(),
            Self::Provider(ProviderError::Unavailable) => error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("open_food_facts_unavailable"),
                "Open Food Facts did not answer; try again in a minute, or log \
                 the closest Food by food_id",
            ),
            Self::Food(error) => error.into_response(),
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}

impl IntoResponse for PhotoError {
    fn into_response(self) -> Response {
        match self {
            Self::Undecodable => AppError::Validation(self.to_string()).into_response(),
            Self::TooLarge => {
                error_response(StatusCode::PAYLOAD_TOO_LARGE, None, &self.to_string())
            }
            Self::Encode | Self::Io(_) => AppError::Internal(self.into()).into_response(),
        }
    }
}

impl IntoResponse for FoodError {
    fn into_response(self) -> Response {
        match self {
            Self::Unavailable(state) => {
                let error = match state {
                    Unavailable::Importing => {
                        "The food database is being imported; try again in a few minutes"
                    }
                    Unavailable::Failed => {
                        "The food database could not be imported; it is retried when the API restarts"
                    }
                };
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    Json(json!({
                        "error": error,
                        "status": 503,
                        "code": "food_database_unavailable",
                        "state": state,
                    })),
                )
                    .into_response()
            }
            Self::Validation(message) => AppError::Validation(message).into_response(),
            Self::NotFound(_) => AppError::NotFound(self.to_string()).into_response(),
            Self::Database(error) => AppError::from(error).into_response(),
        }
    }
}
