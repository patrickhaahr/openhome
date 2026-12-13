use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

use crate::error::{AppError, Result};

use super::calendar::{self, CalendarDay, TIME_ZONE_NAME};
use super::noop_merge::{self, WorkoutOrigin, WorkoutRow};
use super::noop_source::{
    self, COMPUTED_DEVICE_ID, Coverage, DaySync, IMPORTED_DEVICE_ID, Installation, NoopSync,
    Stream, SyncRange,
};

pub const MAX_LOGGED_ROWS: usize = 500;
pub const MAX_NOOP_WORKOUTS: usize = 24;

pub(super) const WORKOUT_STREAMS: [Stream; 1] = [Stream::Workout];

#[derive(Debug, Serialize)]
pub struct WorkoutsOnDay {
    pub day: String,
    pub time_zone: &'static str,
    pub day_start: String,
    pub day_end: String,
    pub workouts: Vec<LoggedWorkout>,
    pub noop_workouts: Vec<NoopWorkout>,
    pub noop: NoopSync<WorkoutCoverage>,
}

#[derive(Debug, Serialize)]
pub struct LoggedWorkout {
    pub id: i64,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub exercises: Vec<LoggedExercise>,
}

#[derive(Debug, Serialize)]
pub struct LoggedExercise {
    pub exercise_id: i64,
    pub exercise: String,
    pub category: String,
    pub notes: Option<String>,
    pub sets: Vec<LoggedSet>,
}

#[derive(Debug, Serialize)]
pub struct LoggedSet {
    pub set_number: i64,
    pub reps: Option<i64>,
    pub added_weight_kg: Option<f64>,
    pub hold_duration_s: Option<i64>,
    pub rpe: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct NoopWorkout {
    pub start: String,
    pub end: String,
    pub sport: String,
    pub origin: WorkoutOrigin,
    pub duration_min: Option<f64>,
    pub avg_hr_bpm: Option<f64>,
    pub max_hr_bpm: Option<f64>,
    pub strain_score: Option<f64>,
    pub energy_kcal: Option<f64>,
    pub distance_m: Option<f64>,
    pub steps: Option<i64>,
    pub notes: Option<String>,
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct WorkoutCoverage {
    pub workouts: Coverage,
}

pub async fn workouts_on_day(
    db: &SqlitePool,
    noop_db: &SqlitePool,
    day: CalendarDay,
) -> Result<WorkoutsOnDay> {
    let workouts = logged_workouts(db, day).await?;
    let installation = noop_source::active_installation(noop_db).await?;
    let sync = SyncRange::load(noop_db, installation.as_ref(), &WORKOUT_STREAMS, day, day).await?;
    let mut rows = noop_workout_rows(noop_db, installation.as_ref(), day, day).await?;
    let noop_workouts = noop_merge::merge_workouts(rows.remove(&day).unwrap_or_default())
        .iter()
        .map(noop_workout)
        .collect::<Result<_>>()?;
    let noop = workout_sync(installation.as_ref(), &sync, day);
    Ok(WorkoutsOnDay {
        day: day.to_string(),
        time_zone: TIME_ZONE_NAME,
        day_start: calendar::iso(day.start()),
        day_end: calendar::iso(day.end()),
        workouts,
        noop_workouts,
        noop,
    })
}

pub(super) fn workout_sync(
    installation: Option<&Installation>,
    sync: &SyncRange,
    day: CalendarDay,
) -> NoopSync<WorkoutCoverage> {
    NoopSync::new(installation, sync.last_push_at, day_sync(sync, day))
}

pub(super) fn day_sync(sync: &SyncRange, day: CalendarDay) -> DaySync<WorkoutCoverage> {
    let DaySync {
        freshness,
        coverage,
    } = sync.day(day);
    DaySync {
        freshness,
        coverage: WorkoutCoverage { workouts: coverage },
    }
}

async fn logged_workouts(db: &SqlitePool, day: CalendarDay) -> Result<Vec<LoggedWorkout>> {
    let date = day.to_string();
    let limit = MAX_LOGGED_ROWS as i64 + 1;
    let rows = sqlx::query!(
        r#"
        SELECT w.id                AS "workout_id!: i64",
               w.name              AS workout_name,
               w.notes             AS workout_notes,
               we.id               AS "entry_id?: i64",
               we.notes            AS entry_notes,
               e.id                AS "exercise_id?: i64",
               e.name              AS "exercise_name?: String",
               e.category          AS "exercise_category?: String",
               s.id                AS "set_id?: i64",
               s.set_number        AS "set_number?: i64",
               s.reps,
               s.weight_kg,
               s.duration_seconds,
               s.rpe,
               s.notes             AS set_notes
        FROM workouts w
        LEFT JOIN workout_exercises we ON we.workout_id = w.id
        LEFT JOIN exercises e ON e.id = we.exercise_id
        LEFT JOIN sets s ON s.workout_exercise_id = we.id
        WHERE w.date = $1
        ORDER BY w.id, we.order_index, we.id, s.set_number, s.id
        LIMIT $2
        "#,
        date,
        limit
    )
    .fetch_all(db)
    .await?;
    if rows.len() > MAX_LOGGED_ROWS {
        return Err(AppError::Unprocessable(format!(
            "The Workouts logged on {day} have more than {MAX_LOGGED_ROWS} Set rows; refusing to \
             return a truncated day"
        )));
    }

    let mut workouts: Vec<LoggedWorkout> = Vec::new();
    let mut last_entry_id = None;
    for row in rows {
        if workouts
            .last()
            .is_none_or(|workout| workout.id != row.workout_id)
        {
            workouts.push(LoggedWorkout {
                id: row.workout_id,
                name: row.workout_name,
                notes: row.workout_notes,
                exercises: Vec::new(),
            });
        }
        let workout = workouts.last_mut().expect("pushed above");
        let (Some(entry_id), Some(exercise_id), Some(exercise), Some(category)) = (
            row.entry_id,
            row.exercise_id,
            row.exercise_name,
            row.exercise_category,
        ) else {
            continue;
        };
        if last_entry_id != Some(entry_id) {
            last_entry_id = Some(entry_id);
            workout.exercises.push(LoggedExercise {
                exercise_id,
                exercise,
                category,
                notes: row.entry_notes,
                sets: Vec::new(),
            });
        }
        let (Some(_), Some(set_number)) = (row.set_id, row.set_number) else {
            continue;
        };
        workout
            .exercises
            .last_mut()
            .expect("pushed above")
            .sets
            .push(LoggedSet {
                set_number,
                reps: row.reps,
                added_weight_kg: row.weight_kg,
                hold_duration_s: row.duration_seconds,
                rpe: row.rpe,
                notes: row.set_notes,
            });
    }
    Ok(workouts)
}

pub(super) async fn noop_workout_rows(
    pool: &SqlitePool,
    installation: Option<&Installation>,
    from: CalendarDay,
    to: CalendarDay,
) -> Result<BTreeMap<CalendarDay, Vec<WorkoutRow>>> {
    let mut days: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let Some(installation) = installation else {
        return Ok(days);
    };
    let records: Vec<WorkoutRow> = sqlx::query_as(
        "SELECT device_id, start_ts, end_ts, sport, source AS origin, duration_s, energy_kcal, avg_hr, \
                max_hr, strain, distance_m, steps, notes, \
                COALESCE(zones_json, '') != '' AS has_zones \
         FROM workout \
         WHERE source_id = ? AND start_ts >= ? AND start_ts < ? \
         ORDER BY CASE device_id WHEN ? THEN 0 WHEN ? THEN 1 ELSE 2 END, \
                  device_id, start_ts, sport LIMIT ?",
    )
    .bind(&installation.source_id)
    .bind(from.start().timestamp())
    .bind(to.end().timestamp())
    .bind(IMPORTED_DEVICE_ID)
    .bind(COMPUTED_DEVICE_ID)
    .bind((from.days_until(to) + 1) * MAX_NOOP_WORKOUTS as i64 + 1)
    .fetch_all(pool)
    .await?;
    for record in records {
        let day = CalendarDay::from_timestamp(record.start_ts)?;
        let rows = days.entry(day).or_default();
        if rows.len() == MAX_NOOP_WORKOUTS {
            return Err(AppError::Unprocessable(format!(
                "More than {MAX_NOOP_WORKOUTS} NOOP workouts start on {day}; refusing to return a \
                 truncated day"
            )));
        }
        calendar::from_unix(record.end_ts)
            .ok_or_else(|| anyhow::anyhow!("NOOP timestamp {} is out of range", record.end_ts))?;
        rows.push(record);
    }
    Ok(days)
}

fn noop_workout(row: &WorkoutRow) -> Result<NoopWorkout> {
    Ok(NoopWorkout {
        start: calendar::iso_from_unix(row.start_ts)?,
        end: calendar::iso_from_unix(row.end_ts)?,
        sport: row.sport.clone(),
        origin: row.origin,
        duration_min: row.duration_s.map(|seconds| seconds / 60.0),
        avg_hr_bpm: row.avg_hr,
        max_hr_bpm: row.max_hr,
        strain_score: row.strain,
        energy_kcal: row.energy_kcal,
        distance_m: row.distance_m,
        steps: row.steps,
        notes: row.notes.clone(),
        source: row.device_id.clone(),
    })
}
