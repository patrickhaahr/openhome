use std::collections::HashMap;

use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::{AppError, Result};

use super::calendar::{self, CalendarDay, TIME_ZONE_NAME, days};
use super::noop_merge::{self, WorkoutOrigin, WorkoutRow};
use super::noop_source::{self, COMPUTED_DEVICE_ID, DaySync, IMPORTED_DEVICE_ID, SyncRange};
use super::recovery::{
    self, DailyMetrics, Measurement, NoopCoverage, NoopMetric, RECOVERY_STREAMS,
};
use super::trend::{self, BODY_WEIGHT_SOURCE, KILOGRAMS};
use super::workouts::{self, WORKOUT_STREAMS, WorkoutCoverage};

pub const MAX_LOGGED_ENTRIES: usize = 1000;
pub const MAX_RESPONSE_BYTES: usize = 512 * 1024;

#[derive(Debug, Serialize)]
pub struct TrainingContext {
    pub from_day: String,
    pub to_day: String,
    pub time_zone: &'static str,
    pub noop: ContextSync,
    pub days: Vec<ContextDay>,
}

#[derive(Debug, Serialize)]
pub struct ContextSync {
    pub installation_id: Option<String>,
    pub imported_device_id: &'static str,
    pub computed_device_id: &'static str,
    pub last_push_at: PushWatermarks,
}

#[derive(Debug, Serialize)]
pub struct PushWatermarks {
    pub recovery: Option<String>,
    pub workouts: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ContextDay {
    pub day: String,
    pub workouts: Vec<WorkoutSummary>,
    pub noop_workouts: Vec<NoopWorkoutSummary>,
    pub body_weight: Measurement<f64>,
    pub sleep_duration: Measurement<f64>,
    pub resting_hr: Measurement<f64>,
    pub hrv_rmssd: Measurement<f64>,
    pub steps: Measurement<i64>,
    pub noop: ContextDaySync,
}

#[derive(Debug, Serialize)]
pub struct WorkoutSummary {
    pub id: i64,
    pub name: Option<String>,
    pub exercises: Vec<ExerciseSummary>,
}

#[derive(Debug, Serialize)]
pub struct ExerciseSummary {
    pub exercise: String,
    pub sets: i64,
    pub best_reps: Option<i64>,
    pub best_added_weight_kg: Option<f64>,
    pub best_hold_duration_s: Option<i64>,
    pub best_rpe: Option<i64>,
    pub volume_kg: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct NoopWorkoutSummary {
    pub start: String,
    pub end: String,
    pub sport: String,
    pub origin: WorkoutOrigin,
    pub duration_min: Option<f64>,
    pub avg_hr_bpm: Option<f64>,
    pub strain_score: Option<f64>,
    pub steps: Option<i64>,
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct ContextDaySync {
    pub recovery: DaySync<NoopCoverage>,
    pub workouts: DaySync<WorkoutCoverage>,
}

pub async fn training_context(
    db: &SqlitePool,
    noop_db: &SqlitePool,
    from_day: CalendarDay,
    to_day: CalendarDay,
) -> Result<TrainingContext> {
    let (mut logged, mut body_weights, installation) = tokio::try_join!(
        logged_workouts(db, from_day, to_day),
        trend::body_weights(db, from_day, to_day),
        noop_source::active_installation(noop_db),
    )?;
    let current = installation.as_ref();
    let (recovery_sync, workout_sync, metrics, mut workouts) = tokio::try_join!(
        SyncRange::load(noop_db, current, &RECOVERY_STREAMS, from_day, to_day),
        SyncRange::load(noop_db, current, &WORKOUT_STREAMS, from_day, to_day),
        DailyMetrics::load(noop_db, current, from_day, to_day, true),
        workouts::noop_workout_rows(noop_db, current, from_day, to_day),
    )?;
    let mut context_days = Vec::new();
    for day in days(from_day, to_day) {
        let key = day.to_string();
        let body_weight = body_weights.remove(&key);
        let daily = metrics.resolve(&key);
        context_days.push(ContextDay {
            workouts: logged.remove(&key).unwrap_or_default(),
            day: key,
            noop_workouts: noop_merge::merge_workouts(workouts.remove(&day).unwrap_or_default())
                .iter()
                .map(noop_workout)
                .collect::<Result<_>>()?,
            body_weight: Measurement {
                value: body_weight,
                unit: KILOGRAMS,
                source: body_weight.map(|_| BODY_WEIGHT_SOURCE),
            },
            sleep_duration: NoopMetric::SleepDuration.measurement(&daily),
            resting_hr: NoopMetric::RestingHeartRate.measurement(&daily),
            hrv_rmssd: NoopMetric::Hrv.measurement(&daily),
            steps: Measurement::new(daily.steps, recovery::COUNT),
            noop: ContextDaySync {
                recovery: recovery::day_sync(&recovery_sync, day),
                workouts: workouts::day_sync(&workout_sync, day),
            },
        });
    }

    Ok(TrainingContext {
        from_day: from_day.to_string(),
        to_day: to_day.to_string(),
        time_zone: TIME_ZONE_NAME,
        noop: ContextSync {
            installation_id: installation.map(|installation| installation.source_id),
            imported_device_id: IMPORTED_DEVICE_ID,
            computed_device_id: COMPUTED_DEVICE_ID,
            last_push_at: PushWatermarks {
                recovery: recovery_sync.last_push_at.map(calendar::iso),
                workouts: workout_sync.last_push_at.map(calendar::iso),
            },
        },
        days: context_days,
    })
}

async fn logged_workouts(
    db: &SqlitePool,
    from_day: CalendarDay,
    to_day: CalendarDay,
) -> Result<HashMap<String, Vec<WorkoutSummary>>> {
    let from = from_day.to_string();
    let to = to_day.to_string();
    let limit = MAX_LOGGED_ENTRIES as i64 + 1;
    let rows = sqlx::query!(
        r#"
        SELECT w.date                  AS "date!: String",
               w.id                    AS "workout_id!: i64",
               w.name                  AS workout_name,
               e.name                  AS "exercise?: String",
               COUNT(s.id)             AS "sets!: i64",
               MAX(s.reps)             AS "best_reps?: i64",
               MAX(s.weight_kg)        AS "best_added_weight_kg?: f64",
               MAX(s.duration_seconds) AS "best_hold_duration_s?: i64",
               MAX(s.rpe)              AS "best_rpe?: i64",
               CAST(SUM(COALESCE(s.reps, s.duration_seconds) * COALESCE(s.weight_kg, 0.0))
                    AS REAL)           AS "volume_kg?: f64"
        FROM workouts w
        LEFT JOIN workout_exercises we ON we.workout_id = w.id
        LEFT JOIN exercises e ON e.id = we.exercise_id
        LEFT JOIN sets s ON s.workout_exercise_id = we.id
        WHERE w.date BETWEEN $1 AND $2
        GROUP BY w.id, we.id
        ORDER BY w.date, w.id, we.order_index, we.id
        LIMIT $3
        "#,
        from,
        to,
        limit
    )
    .fetch_all(db)
    .await?;
    if rows.len() > MAX_LOGGED_ENTRIES {
        return Err(AppError::Unprocessable(format!(
            "The Workouts logged from {from_day} to {to_day} have more than {MAX_LOGGED_ENTRIES} \
             Exercise entries; refusing to return a truncated Training Context"
        )));
    }

    let mut by_day: HashMap<String, Vec<WorkoutSummary>> = HashMap::new();
    for row in rows {
        let workouts = by_day.entry(row.date).or_default();
        if workouts
            .last()
            .is_none_or(|workout| workout.id != row.workout_id)
        {
            workouts.push(WorkoutSummary {
                id: row.workout_id,
                name: row.workout_name,
                exercises: Vec::new(),
            });
        }
        let Some(exercise) = row.exercise else {
            continue;
        };
        workouts
            .last_mut()
            .expect("pushed above")
            .exercises
            .push(ExerciseSummary {
                exercise,
                sets: row.sets,
                best_reps: row.best_reps,
                best_added_weight_kg: row.best_added_weight_kg,
                best_hold_duration_s: row.best_hold_duration_s,
                best_rpe: row.best_rpe,
                volume_kg: row.volume_kg,
            });
    }
    Ok(by_day)
}

pub(super) fn noop_workout(row: &WorkoutRow) -> Result<NoopWorkoutSummary> {
    Ok(NoopWorkoutSummary {
        start: calendar::iso_from_unix(row.start_ts)?,
        end: calendar::iso_from_unix(row.end_ts)?,
        sport: row.sport.clone(),
        origin: row.origin,
        duration_min: row.duration_s.map(|seconds| seconds / 60.0),
        avg_hr_bpm: row.avg_hr,
        strain_score: row.strain,
        steps: row.steps,
        source: row.device_id.clone(),
    })
}
