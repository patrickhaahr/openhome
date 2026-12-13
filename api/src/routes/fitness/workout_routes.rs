use anyhow::Context;
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};

use super::workout_detail::{WorkoutDetail, WorkoutHistory, get_workout_detail, read_workouts};
use super::{History, HistoryQuery, Receipt, WORKOUT_REPLAY, parse_client_revision, validate_date};
use crate::error::{AppError, Result};
use crate::services::request::Patch;

#[derive(Debug, Deserialize, Serialize)]
struct SetInput {
    set_number: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    reps: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    weight_kg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_seconds: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rpe: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct WorkoutExerciseInput {
    exercise_id: i64,
    order_index: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
    sets: Vec<SetInput>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CreateWorkout {
    #[serde(skip_serializing)]
    request_id: Option<String>,
    date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
    exercises: Vec<WorkoutExerciseInput>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateWorkout {
    client_revision: Option<i64>,
    date: Option<String>,
    #[serde(default)]
    name: Patch<String>,
    #[serde(default)]
    notes: Patch<String>,
    exercises: Option<Vec<WorkoutExerciseInput>>,
}

fn validate_set(set: &SetInput) -> Result<()> {
    if set.reps.is_none() && set.duration_seconds.is_none() {
        return Err(AppError::Validation(format!(
            "Set {} must have 'reps' or 'duration_seconds'",
            set.set_number
        )));
    }
    if let Some(rpe) = set.rpe
        && !(1..=10).contains(&rpe)
    {
        return Err(AppError::Validation(format!(
            "Set {} RPE {} is out of range (1-10)",
            set.set_number, rpe
        )));
    }
    Ok(())
}

fn validate_workout_exercises(exercises: &[WorkoutExerciseInput]) -> Result<()> {
    for entry in exercises {
        for set in &entry.sets {
            validate_set(set)?;
        }
    }
    Ok(())
}

async fn insert_exercises(
    tx: &mut sqlx::SqliteConnection,
    workout_id: i64,
    exercises: Vec<WorkoutExerciseInput>,
) -> Result<()> {
    let mut sets = Vec::new();
    for entry in exercises {
        let exercise_row = sqlx::query!(
            r#"
            INSERT INTO workout_exercises (workout_id, exercise_id, order_index, notes)
            VALUES ($1, $2, $3, $4)
            "#,
            workout_id,
            entry.exercise_id,
            entry.order_index,
            entry.notes
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(db_err) if db_err.is_foreign_key_violation() => {
                AppError::Unprocessable(format!("Exercise with id {} not found", entry.exercise_id))
            }
            other => anyhow::Error::new(other)
                .context("Failed to insert exercise entry")
                .into(),
        })?;
        let id = exercise_row.last_insert_rowid();
        sets.extend(entry.sets.into_iter().map(|set| (id, set)));
    }

    for batch in sets.chunks(128) {
        sqlx::QueryBuilder::new(
            "INSERT INTO sets (workout_exercise_id, set_number, reps, weight_kg, duration_seconds, rpe, notes) ",
        )
        .push_values(batch, |mut row, (entry, set)| {
            row.push_bind(*entry)
                .push_bind(set.set_number)
                .push_bind(set.reps)
                .push_bind(set.weight_kg)
                .push_bind(set.duration_seconds)
                .push_bind(set.rpe)
                .push_bind(&set.notes);
        })
        .build()
        .execute(&mut *tx)
        .await
        .context("Failed to insert workout sets")?;
    }
    Ok(())
}

pub(super) fn workout_router() -> Router<crate::AppState> {
    Router::new()
        .route("/api/workouts", get(list_workouts).post(create_workout))
        .route(
            "/api/workouts/{id}",
            get(get_workout)
                .patch(update_workout)
                .delete(delete_workout),
        )
}

async fn list_workouts(
    State(state): State<crate::AppState>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<WorkoutHistory>> {
    let mut tx = state.db.begin().await?;
    let workouts = read_workouts(&mut tx, History::Page(query)).await?;
    tx.commit().await?;
    Ok(Json(workouts))
}

async fn get_workout(
    State(state): State<crate::AppState>,
    Path(id): Path<i64>,
) -> Result<Json<WorkoutDetail>> {
    let workout = get_workout_detail(&state, id).await?;
    Ok(Json(workout))
}

async fn replay_workout(
    state: &crate::AppState,
    receipt: &Receipt,
) -> Result<Option<WorkoutDetail>> {
    let Some(stored) = sqlx::query!(
        "SELECT workout_id, request FROM workout_receipts WHERE request_id = $1",
        receipt.request_id
    )
    .fetch_optional(&state.db)
    .await
    .context("Failed to read workout receipt")?
    else {
        return Ok(None);
    };
    let workout_id = receipt.target(&stored.request, stored.workout_id, &WORKOUT_REPLAY)?;
    get_workout_detail(state, workout_id).await.map(Some)
}

async fn create_workout(
    State(state): State<crate::AppState>,
    Json(mut payload): Json<CreateWorkout>,
) -> Result<(StatusCode, Json<WorkoutDetail>)> {
    payload.date = validate_date(&payload.date)?;
    validate_workout_exercises(&payload.exercises)?;
    let receipt = Receipt::for_create(payload.request_id.as_deref(), &payload)?;
    if let Some(receipt) = &receipt
        && let Some(workout) = replay_workout(&state, receipt).await?
    {
        return Ok((StatusCode::OK, Json(workout)));
    }

    let mut tx = state
        .db
        .begin()
        .await
        .context("Failed to start transaction")?;

    let workout_id = sqlx::query!(
        r#"
        INSERT INTO workouts (date, name, notes)
        VALUES ($1, $2, $3)
        "#,
        payload.date,
        payload.name,
        payload.notes
    )
    .execute(&mut *tx)
    .await
    .context("Failed to create workout")?
    .last_insert_rowid();

    if let Some(receipt) = &receipt {
        let claimed = sqlx::query_scalar!(
            r#"
            INSERT INTO workout_receipts (request_id, workout_id, request)
            VALUES ($1, $2, $3)
            ON CONFLICT (request_id) DO NOTHING
            RETURNING request_id
            "#,
            receipt.request_id,
            workout_id,
            receipt.request
        )
        .fetch_optional(&mut *tx)
        .await
        .context("Failed to store receipt")?;
        if claimed.is_none() {
            tx.rollback()
                .await
                .context("Failed to roll back transaction")?;
            let workout = replay_workout(&state, receipt).await?.ok_or_else(|| {
                AppError::Conflict("Retry receipt unavailable; list workouts first".into())
            })?;
            return Ok((StatusCode::OK, Json(workout)));
        }
    }

    insert_exercises(&mut tx, workout_id, payload.exercises).await?;
    tx.commit().await.context("Failed to commit transaction")?;

    let workout = get_workout_detail(&state, workout_id).await?;
    Ok((StatusCode::CREATED, Json(workout)))
}

async fn update_workout(
    State(state): State<crate::AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateWorkout>,
) -> Result<Json<WorkoutDetail>> {
    let date = payload.date.as_deref().map(validate_date).transpose()?;
    if let Some(exercises) = &payload.exercises {
        validate_workout_exercises(exercises)?;
    }
    let client_revision = parse_client_revision(payload.client_revision)?;

    let mut tx = state
        .db
        .begin()
        .await
        .context("Failed to start transaction")?;

    let (name_set, name) = payload.name.into_parts();
    let (notes_set, notes) = payload.notes.into_parts();
    let result = sqlx::query!(
        r#"
        UPDATE workouts
        SET date = COALESCE($1, date),
            name = CASE WHEN $2 THEN $3 ELSE name END,
            notes = CASE WHEN $4 THEN $5 ELSE notes END,
            client_revision = COALESCE($7, client_revision),
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $6
          AND ($7 IS NULL OR client_revision IS NULL OR client_revision < $7)
        "#,
        date,
        name_set,
        name,
        notes_set,
        notes,
        id,
        client_revision
    )
    .execute(&mut *tx)
    .await
    .context("Failed to update workout")?;

    if result.rows_affected() == 0 {
        tx.rollback()
            .await
            .context("Failed to roll back transaction")?;
        return get_workout_detail(&state, id).await.map(Json);
    }

    if let Some(exercises) = payload.exercises {
        sqlx::query!("DELETE FROM workout_exercises WHERE workout_id = $1", id)
            .execute(&mut *tx)
            .await
            .context("Failed to replace exercises")?;
        insert_exercises(&mut tx, id, exercises).await?;
    }

    tx.commit().await.context("Failed to commit transaction")?;

    let workout = get_workout_detail(&state, id).await?;
    Ok(Json(workout))
}

async fn delete_workout(
    State(state): State<crate::AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode> {
    let result = sqlx::query!("DELETE FROM workouts WHERE id = $1", id)
        .execute(&state.db)
        .await
        .context("Failed to delete workout")?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "Workout with id {id} not found"
        )));
    }

    Ok(StatusCode::NO_CONTENT)
}
