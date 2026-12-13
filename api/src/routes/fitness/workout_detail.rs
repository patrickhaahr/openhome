use std::collections::HashMap;

use crate::error::{AppError, Result};
use anyhow::Context;
use futures_util::TryStreamExt;
use serde_json::value::{RawValue, to_raw_value};
use sqlx::SqliteConnection;

use super::History;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct SetRow {
    #[serde(skip_serializing)]
    workout_exercise_id: i64,
    id: i64,
    set_number: i64,
    reps: Option<i64>,
    #[serde(skip_deserializing)]
    weight_kg: Option<f64>,
    duration_seconds: Option<i64>,
    rpe: Option<i64>,
    notes: Option<String>,
}

#[derive(Debug, serde::Serialize)]
struct WorkoutExercise {
    id: i64,
    order_index: i64,
    notes: Option<String>,
    exercise: ExerciseSummary,
    sets: Vec<SetRow>,
}

#[derive(Debug, serde::Serialize)]
struct ExerciseSummary {
    id: i64,
    name: String,
    category: String,
}

#[derive(Debug, serde::Serialize)]
struct WorkoutHeader {
    id: i64,
    date: String,
    name: Option<String>,
    notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_revision: Option<i64>,
}

#[derive(Debug, serde::Serialize)]
pub struct WorkoutDetail {
    #[serde(flatten)]
    workout: WorkoutHeader,
    exercises: Vec<WorkoutExercise>,
}

pub(super) async fn get_workout_detail(state: &crate::AppState, id: i64) -> Result<WorkoutDetail> {
    let mut tx = state.db.begin().await?;
    let workout = sqlx::query_as!(
        WorkoutHeader,
        r#"
        SELECT CAST(id AS INTEGER) AS id, CAST(date AS TEXT) AS date, name, notes, client_revision
        FROM workouts WHERE id = $1
        "#,
        id
    )
    .fetch_optional(&mut *tx)
    .await
    .context("Failed to fetch workout")?
    .ok_or_else(|| AppError::NotFound(format!("Workout with id {id} not found")))?;

    let mut exercises = exercises_for(&mut tx, &[id]).await?;
    tx.commit().await?;
    Ok(WorkoutDetail {
        workout,
        exercises: exercises.remove(&id).unwrap_or_default(),
    })
}

pub(super) type WorkoutHistory = Vec<Box<RawValue>>;

pub(super) async fn read_workouts(
    db: &mut SqliteConnection,
    history: History,
) -> Result<WorkoutHistory> {
    let (from, to, limit) = history.bounds();
    let mut workouts = sqlx::query_as!(
        WorkoutHeader,
        r#"
        SELECT CAST(id AS INTEGER) AS id, CAST(date AS TEXT) AS date, name, notes, client_revision
        FROM workouts
        WHERE ($1 IS NULL OR date >= $1)
          AND ($2 IS NULL OR date <= $2)
        ORDER BY date DESC, id DESC
        LIMIT $3
        "#,
        from,
        to,
        limit
    )
    .fetch_all(&mut *db)
    .await
    .context("Failed to fetch workout page")?
    .into_iter();
    let mut details = Vec::with_capacity(workouts.len());
    while !workouts.as_slice().is_empty() {
        let ids: Vec<_> = workouts.as_slice().iter().take(500).map(|w| w.id).collect();
        let mut exercises = exercises_for(db, &ids).await?;
        for workout in workouts.by_ref().take(ids.len()) {
            let item = WorkoutDetail {
                exercises: exercises.remove(&workout.id).unwrap_or_default(),
                workout,
            };
            details.push(to_raw_value(&item).context("Failed to encode workout")?);
        }
    }
    Ok(details)
}

async fn exercises_for(
    db: &mut SqliteConnection,
    workout_ids: &[i64],
) -> Result<HashMap<i64, Vec<WorkoutExercise>>> {
    let ids = serde_json::to_string(workout_ids).context("Failed to encode workout IDs")?;
    let entries = sqlx::query!(
        r#"
        SELECT we.id AS "id!", we.workout_id, we.order_index, we.notes,
               e.id AS "exercise_id!", e.name, e.category
        FROM workout_exercises we
        JOIN exercises e ON e.id = we.exercise_id
        WHERE we.workout_id IN (SELECT value FROM json_each($1))
        "#,
        ids
    )
    .fetch_all(&mut *db)
    .await
    .context("Failed to fetch workout exercises")?;
    let mut groups = sqlx::query!(
        r#"
        SELECT s.weight_kg,
               json_group_array(json_array(
                   s.workout_exercise_id, s.id, s.set_number, s.reps, s.duration_seconds, s.rpe, s.notes
               )) AS "records!: String"
        FROM workout_exercises we
        JOIN sets s ON s.workout_exercise_id = we.id
        WHERE we.workout_id IN (SELECT value FROM json_each($1))
        GROUP BY s.weight_kg
        "#,
        ids
    )
    .fetch(db);
    let mut sets = HashMap::<_, Vec<_>>::with_capacity(entries.len());
    while let Some(group) = groups
        .try_next()
        .await
        .context("Failed to fetch workout sets")?
    {
        let records = serde_json::from_str::<Vec<SetRow>>(&group.records)
            .context("Failed to read workout sets")?;
        for mut set in records {
            set.weight_kg = group.weight_kg;
            sets.entry(set.workout_exercise_id).or_default().push(set);
        }
    }

    for group in sets.values_mut() {
        group.sort_unstable_by_key(|set| (set.set_number, set.id));
    }
    let mut exercises = HashMap::<_, Vec<_>>::with_capacity(workout_ids.len());
    for entry in entries {
        exercises
            .entry(entry.workout_id)
            .or_default()
            .push(WorkoutExercise {
                id: entry.id,
                order_index: entry.order_index,
                notes: entry.notes,
                exercise: ExerciseSummary {
                    id: entry.exercise_id,
                    name: entry.name,
                    category: entry.category,
                },
                sets: sets.remove(&entry.id).unwrap_or_default(),
            });
    }
    for group in exercises.values_mut() {
        group.sort_unstable_by_key(|entry| (entry.order_index, entry.id));
    }
    Ok(exercises)
}
