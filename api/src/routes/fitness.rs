use anyhow::Context;
use axum::{Json, Router, extract::State, routing::get};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::services::request::parse_request_id;

mod body_weight;
mod exercises;
mod profile;
mod workout_detail;
mod workout_routes;

use body_weight::{BodyWeightEntry, create_body_weight, list_body_weight};
use exercises::{
    Exercise, combined_progress, create_exercise, delete_exercise, exercise_progress, get_exercise,
    list_exercises, update_exercise,
};
use profile::{Profile, get_profile, update_profile};
use workout_detail::WorkoutHistory;

#[derive(Deserialize)]
struct HistoryQuery {
    from: Option<String>,
    to: Option<String>,
    limit: Option<i64>,
}

enum History {
    All,
    Page(HistoryQuery),
}

impl History {
    fn bounds(self) -> (Option<String>, Option<String>, i64) {
        match self {
            Self::All => (None, None, -1),
            Self::Page(query) => (
                query.from,
                query.to,
                query.limit.unwrap_or(100).clamp(1, 500),
            ),
        }
    }
}

#[derive(Serialize)]
struct FitnessSnapshot {
    exercises: Vec<Exercise>,
    workouts: WorkoutHistory,
    body_weight: Vec<BodyWeightEntry>,
    profile: Profile,
}

async fn snapshot(State(state): State<crate::AppState>) -> Result<Json<FitnessSnapshot>> {
    let mut tx = state.db.begin().await?;
    let snapshot = FitnessSnapshot {
        exercises: exercises::read_exercises(&mut *tx, exercises::ListExercises::default()).await?,
        workouts: workout_detail::read_workouts(&mut tx, History::All).await?,
        body_weight: body_weight::read_body_weight(&mut *tx, History::All).await?,
        profile: profile::read_profile(&mut *tx).await?,
    };
    tx.commit().await?;
    Ok(Json(snapshot))
}

struct Receipt {
    request_id: String,
    request: String,
}

impl Receipt {
    fn for_create(request_id: Option<&str>, payload: &impl Serialize) -> Result<Option<Self>> {
        let Some(request_id) = request_id else {
            return Ok(None);
        };
        Ok(Some(Self {
            request_id: parse_request_id(request_id).map_err(AppError::Validation)?,
            request: serde_json::to_string(payload).context("Failed to encode receipt")?,
        }))
    }

    fn target(
        &self,
        stored_request: &str,
        stored_target: Option<i64>,
        wording: &ReplayWording,
    ) -> Result<i64> {
        if stored_request != self.request {
            return Err(AppError::Conflict(wording.changed.into()));
        }
        stored_target.ok_or_else(|| AppError::Conflict(wording.cleared.into()))
    }
}

struct ReplayWording {
    changed: &'static str,
    cleared: &'static str,
}

const EXERCISE_REPLAY: ReplayWording = ReplayWording {
    changed: "request_id was already used for a different Exercise; use a new ID for a new Exercise",
    cleared: "The retried Exercise was deleted; use a new request_id to create it again",
};
const WORKOUT_REPLAY: ReplayWording = ReplayWording {
    changed: "request_id was already used for a different Workout; use a new ID for a new Workout",
    cleared: "The retried Workout was deleted; use a new request_id to log it again",
};
const BODY_WEIGHT_REPLAY: ReplayWording = ReplayWording {
    changed: "request_id was already used for a different Body Weight; use a new ID for a new record",
    cleared: "The retried Body Weight was removed; use a new request_id to record it again",
};

fn parse_client_revision(revision: Option<i64>) -> Result<Option<i64>> {
    if revision.is_some_and(|revision| revision < 1) {
        return Err(AppError::Validation(
            "client_revision must be 1 or greater".to_string(),
        ));
    }
    Ok(revision)
}

fn validate_date(date: &str) -> Result<String> {
    let parsed = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("Invalid date '{date}': must be YYYY-MM-DD")))?;
    Ok(parsed.format("%Y-%m-%d").to_string())
}

pub fn router() -> Router<crate::AppState> {
    Router::new()
        .route("/api/fitness/snapshot", get(snapshot))
        .route("/api/exercises", get(list_exercises).post(create_exercise))
        .route(
            "/api/exercises/{id}",
            get(get_exercise)
                .patch(update_exercise)
                .delete(delete_exercise),
        )
        .route("/api/exercises/progress", get(combined_progress))
        .route("/api/exercises/{id}/progress", get(exercise_progress))
        .merge(workout_routes::workout_router())
        .route(
            "/api/body_weight",
            get(list_body_weight).post(create_body_weight),
        )
        .route("/api/profile", get(get_profile).patch(update_profile))
}
