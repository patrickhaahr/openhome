use anyhow::Context;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::{AppError, Result};

use super::calendar::{self, CalendarDay};
use super::context::{self, NoopWorkoutSummary};
use super::noop_merge::{self, WorkoutRow};
use super::noop_source::{self, Installation, NoopSync, SyncRange};
use super::route;
use super::workouts::{self, WORKOUT_STREAMS};

mod heart_rate;
mod types;

use heart_rate::{
    HrSample, avg_pace, heart_rate, heart_rate_recovery, heart_rate_series, heart_rate_zones,
    profile_hr_max,
};
pub use types::{
    HeartRate, HeartRatePoint, HeartRateRecovery, HeartRateSeries, HeartRateZone, HeartRateZones,
    HrBasis, NoopWorkoutDetail, RecoveryMark, Unavailable, UnavailableReason,
};

pub const MAX_DURATION_S: i64 = 24 * 60 * 60;
const SAMPLES_AFTER_END_S: i64 = 315;
const BASE_BUCKET_S: i64 = 15;
const RECOVERY_BPM_RANGE: std::ops::RangeInclusive<i64> = 30..=250;
const ELIGIBILITY_LOOKBACK_S: i64 = 300;
const ELIGIBILITY_FRACTION_OF_HR_MAX: f64 = 0.70;
const MIN_SUSTAINED_S: i64 = 120;
const MAX_CONTINUOUS_GAP_S: i64 = 10;
const END_WINDOW_S: i64 = 30;
const MARK_TOLERANCE_S: i64 = 15;
const MIN_READING_SAMPLES: usize = 3;
const MAX_SERIES_POINTS: i64 = 300;
const ZONE_LOWER_EDGES: [f64; 5] = [0.50, 0.60, 0.70, 0.80, 0.90];
const MAX_MEDIAN_GAP_S: i64 = 300;

#[derive(Debug, Serialize)]
pub struct NoopLogEntry {
    #[serde(flatten)]
    pub summary: NoopWorkoutSummary,
    pub detail: Option<NoopWorkoutDetail>,
}

pub async fn noop_workout_log(
    db: &SqlitePool,
    pool: &SqlitePool,
    from: CalendarDay,
    to: CalendarDay,
) -> Result<Vec<NoopLogEntry>> {
    let Some(installation) = noop_source::active_installation(pool).await? else {
        return Ok(Vec::new());
    };
    let (rows, sync, hr_max) = tokio::try_join!(
        workouts::noop_workout_rows(pool, Some(&installation), from, to),
        SyncRange::load(pool, Some(&installation), &WORKOUT_STREAMS, from, to),
        profile_hr_max(db),
    )?;
    let mut entries = Vec::new();
    for (day, rows) in rows {
        for row in noop_merge::merge_workouts(rows) {
            let summary = context::noop_workout(&row)?;
            let detail = if row.end_ts - row.start_ts > MAX_DURATION_S {
                None
            } else {
                let noop = workouts::workout_sync(Some(&installation), &sync, day);
                Some(read_detail(pool, &installation, row, hr_max, noop, false).await?)
            };
            entries.push(NoopLogEntry { summary, detail });
        }
    }
    Ok(entries)
}

pub async fn noop_workout_detail(
    db: &SqlitePool,
    pool: &SqlitePool,
    source: &str,
    start: DateTime<Utc>,
    sport: Option<&str>,
    include_route: bool,
) -> Result<NoopWorkoutDetail> {
    let not_found = || {
        let sport = sport.map(|sport| format!("{sport} ")).unwrap_or_default();
        AppError::NotFound(format!(
            "No {sport}NOOP Workout from '{source}' starts at {}",
            calendar::iso(start)
        ))
    };
    let installation = noop_source::active_installation(pool)
        .await?
        .ok_or_else(not_found)?;
    let day = CalendarDay::of(start);
    let sport_key = sport.map(str::to_lowercase);
    let mut matches: Vec<WorkoutRow> = noop_merge::merge_workouts(
        workouts::noop_workout_rows(pool, Some(&installation), day, day)
            .await?
            .remove(&day)
            .unwrap_or_default(),
    )
    .into_iter()
    .filter(|row| {
        row.device_id == source
            && row.start_ts == start.timestamp()
            && sport_key
                .as_ref()
                .is_none_or(|key| row.sport.to_lowercase() == *key)
    })
    .collect();
    if let Some(sport) = sport
        && matches.len() > 1
        && matches.iter().any(|row| row.sport == sport)
    {
        matches.retain(|row| row.sport == sport);
    }
    if matches.len() > 1 {
        let mut sports: Vec<&str> = matches.iter().map(|row| row.sport.as_str()).collect();
        sports.sort_unstable();
        return Err(AppError::Conflict(format!(
            "{} NOOP Workouts from '{source}' start at {} ({}); pass the listed sport to choose \
             one",
            matches.len(),
            calendar::iso(start),
            sports.join(", ")
        )));
    }
    let workout = matches.pop().ok_or_else(not_found)?;
    if workout.end_ts - workout.start_ts > MAX_DURATION_S {
        return Err(AppError::Unprocessable(format!(
            "The NOOP Workout from '{source}' starting at {} lasts more than 24 hours; refusing to \
             read its heart rate",
            calendar::iso(start)
        )));
    }

    let (sync, hr_max) = tokio::try_join!(
        SyncRange::load(pool, Some(&installation), &WORKOUT_STREAMS, day, day),
        profile_hr_max(db),
    )?;
    let noop = workouts::workout_sync(Some(&installation), &sync, day);
    read_detail(pool, &installation, workout, hr_max, noop, include_route).await
}

async fn read_detail(
    pool: &SqlitePool,
    installation: &Installation,
    workout: WorkoutRow,
    hr_max: Option<i64>,
    noop: NoopSync<workouts::WorkoutCoverage>,
    include_route: bool,
) -> Result<NoopWorkoutDetail> {
    let (series, polyline): (String, Option<String>) = sqlx::query_as(
        "SELECT json_group_array(json_array(ts, bpm)),
                (SELECT route_polyline FROM workout
                 WHERE source_id = ?1 AND device_id = ?5 AND start_ts = ?3 AND sport = ?6)
         FROM (SELECT ts, bpm FROM hr_sample
               WHERE source_id = ?1 AND device_id = ?2 AND ts BETWEEN ?3 AND ?4 ORDER BY ts)",
    )
    .bind(&installation.source_id)
    .bind(noop_source::IMPORTED_DEVICE_ID)
    .bind(workout.start_ts)
    .bind(workout.end_ts + SAMPLES_AFTER_END_S)
    .bind(&workout.device_id)
    .bind(&workout.sport)
    .fetch_one(pool)
    .await?;
    let samples: Vec<HrSample> =
        serde_json::from_str(&series).context("Failed to read strap heart rate")?;
    let in_workout = &samples[..samples.partition_point(|sample| sample.ts < workout.end_ts)];
    let hr_series = heart_rate_series(&workout, in_workout);
    let hr_zones = match hr_max {
        Some(hr_max) if !in_workout.is_empty() => Ok(heart_rate_zones(hr_max, in_workout)),
        Some(_) => Err(UnavailableReason::NoStrapSamples),
        None => Err(UnavailableReason::HrMaxNotConfigured),
    };
    let hr_recovery = match hr_max {
        None => Err(UnavailableReason::HrMaxNotConfigured),
        Some(_) if in_workout.is_empty() => Err(UnavailableReason::NoStrapSamples),
        Some(hr_max) => heart_rate_recovery(&workout, &samples, hr_max),
    };
    let unavailable = Unavailable {
        hr_series: hr_series
            .is_none()
            .then_some(UnavailableReason::NoStrapSamples),
        hr_zones: hr_zones.as_ref().err().copied(),
        hr_recovery: hr_recovery.as_ref().err().copied(),
    };
    let mut fixes = route::decode(polyline.as_deref().unwrap_or_default()).peekable();
    let has_route = fixes.peek().is_some();
    Ok(NoopWorkoutDetail {
        start: calendar::iso_from_unix(workout.start_ts)?,
        end: calendar::iso_from_unix(workout.end_ts)?,
        avg_pace_s_per_km: avg_pace(&workout),
        hr: heart_rate(&workout, in_workout),
        hr_series,
        hr_zones: hr_zones.ok(),
        hr_recovery: hr_recovery.ok(),
        unavailable,
        noop,
        sport: workout.sport,
        origin: workout.origin,
        source: workout.device_id,
        duration_min: workout.duration_s.map(|seconds| seconds / 60.0),
        distance_m: workout.distance_m,
        energy_kcal: workout.energy_kcal,
        steps: workout.steps,
        strain_score: workout.strain,
        has_route,
        route: (include_route && has_route)
            .then(|| route::downsample(fixes.collect(), route::MAX_ROUTE_POINTS)),
    })
}
