use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

use crate::error::{AppError, Result};

use super::calendar::{self, CalendarDay, TIME_ZONE_NAME};
use super::noop_merge::{
    self, DailyRow, Namespace, ResolvedDaily, SessionRow, Sourced, StageMinutes,
};
use super::noop_source::{
    self, COMPUTED_DEVICE_ID, Coverage, DaySync, IMPORTED_DEVICE_ID, Installation, NoopSync,
    Stream, SyncRange,
};
use super::rest;

pub const MAX_SLEEP_SESSIONS: usize = 24;
pub const MAX_JOURNAL_ROWS: usize = 64;

#[derive(Debug, Serialize)]
pub struct RecoveryDay {
    pub day: String,
    pub time_zone: &'static str,
    pub day_start: String,
    pub day_end: String,
    pub sleep: Sleep,
    pub resting_hr: Measurement<f64>,
    pub hrv_rmssd: Measurement<f64>,
    pub skin_temp_deviation: Measurement<f64>,
    pub respiratory_rate: Measurement<f64>,
    pub spo2: Measurement<f64>,
    pub steps: Measurement<i64>,
    pub derived_scores: DerivedScores,
    pub journal: Vec<JournalEntry>,
    pub noop: NoopSync<RecoveryCoverage>,
}

#[derive(Debug, Serialize)]
pub struct Measurement<T> {
    pub value: Option<T>,
    pub unit: &'static str,
    pub source: Option<&'static str>,
}

impl ResolvedDaily {
    pub(super) fn step_count(&self) -> Measurement<i64> {
        match (self.steps.value, self.estimated_steps) {
            (None, Some(value)) => Measurement {
                value: Some(value),
                unit: COUNT,
                source: Some("openhome-motion-estimate"),
            },
            _ => Measurement::new(self.steps, COUNT),
        }
    }
}

impl<T> Measurement<T> {
    pub(super) fn new(sourced: Sourced<T>, unit: &'static str) -> Self {
        Self {
            value: sourced.value,
            unit,
            source: sourced.source.map(Namespace::device_id),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum NoopMetric {
    SleepDuration,
    RestingHeartRate,
    Hrv,
}

impl NoopMetric {
    pub(super) const fn unit(self) -> &'static str {
        match self {
            Self::SleepDuration => MINUTES,
            Self::RestingHeartRate => BEATS_PER_MINUTE,
            Self::Hrv => MILLISECONDS,
        }
    }

    pub(super) const fn reads_sleep(self) -> bool {
        matches!(self, Self::SleepDuration)
    }

    pub(super) fn measurement(self, daily: &ResolvedDaily) -> Measurement<f64> {
        let sourced = match self {
            Self::SleepDuration => daily.total_sleep_min,
            Self::RestingHeartRate => daily.resting_hr,
            Self::Hrv => daily.avg_hrv,
        };
        Measurement::new(sourced, self.unit())
    }
}

#[derive(Debug, Serialize)]
pub struct Sleep {
    pub total: Measurement<f64>,
    pub deep: Measurement<f64>,
    pub rem: Measurement<f64>,
    pub light: Measurement<f64>,
    pub efficiency: Measurement<f64>,
    pub disturbances: Measurement<i64>,
    pub sessions: Vec<SleepSession>,
}

#[derive(Debug, Serialize)]
pub struct SleepStage {
    pub start: String,
    pub end: String,
    pub stage: &'static str,
}

#[derive(Debug, Serialize)]
pub struct SleepSession {
    pub start: String,
    pub end: String,
    pub detected_start: String,
    pub duration_min: f64,
    pub stage_min: Option<StageMinutes>,
    pub stages: Option<Vec<SleepStage>>,
    pub efficiency_fraction: Option<f64>,
    pub resting_hr_bpm: Option<f64>,
    pub hrv_rmssd_ms: Option<f64>,
    pub user_edited: bool,
    pub staging_sparse: Option<bool>,
    pub source: &'static str,
}

#[derive(Debug, Serialize)]
pub struct DerivedScores {
    pub recovery: Measurement<f64>,
    pub strain: Measurement<f64>,
    pub rest: Measurement<f64>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct JournalEntry {
    pub question: String,
    pub answered_yes: bool,
    pub numeric_value: Option<f64>,
    pub notes: Option<String>,
    #[sqlx(rename = "device_id")]
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct NoopCoverage {
    pub daily_metrics: Coverage,
    pub sleep_sessions: Coverage,
}

#[derive(Debug, Serialize)]
pub struct RecoveryCoverage {
    #[serde(flatten)]
    pub night: NoopCoverage,
    pub journal: Coverage,
}

pub(super) struct Night {
    pub sleep: Sleep,
    daily: ResolvedDaily,
    pub noop: NoopSync<NoopCoverage>,
}

pub(super) const MINUTES: &str = "min";
const FRACTION: &str = "fraction";
pub(super) const COUNT: &str = "count";
pub(super) const BEATS_PER_MINUTE: &str = "beats/min";
pub(super) const MILLISECONDS: &str = "ms";
const SCORE: &str = "score_0_100";
const DEGREES_CELSIUS: &str = "degC";
const BREATHS_PER_MINUTE: &str = "breaths/min";
const PERCENT: &str = "percent";
pub const REST_SOURCE: &str = "openhome-derived";

pub(super) const RECOVERY_STREAMS: [Stream; 2] = [Stream::DailyMetric, Stream::SleepSession];

#[derive(Serialize)]
pub struct RecoveryPoint {
    day: String,
    skin_temp_deviation: Measurement<f64>,
    respiratory_rate: Measurement<f64>,
    steps: Measurement<i64>,
    derived_scores: DerivedScores,
}

impl RecoveryPoint {
    fn new(day: String, daily: &ResolvedDaily, rest: Option<f64>) -> Self {
        Self {
            day,
            skin_temp_deviation: Measurement::new(daily.skin_temp_dev_c, DEGREES_CELSIUS),
            respiratory_rate: Measurement::new(daily.resp_rate_bpm, BREATHS_PER_MINUTE),
            steps: daily.step_count(),
            derived_scores: DerivedScores {
                recovery: Measurement::new(daily.recovery, SCORE),
                strain: Measurement::new(daily.strain, SCORE),
                rest: Measurement {
                    value: rest,
                    unit: SCORE,
                    source: rest.map(|_| REST_SOURCE),
                },
            },
        }
    }
}

pub async fn recovery_range(
    pool: &SqlitePool,
    from: CalendarDay,
    to: CalendarDay,
) -> Result<Vec<RecoveryPoint>> {
    let installation = noop_source::active_installation(pool).await?;
    let metrics = DailyMetrics::load(pool, installation.as_ref(), from, to, true).await?;
    let mut history = installation
        .as_ref()
        .map(|installation| rest::History::new(pool, installation, to));
    let mut points = Vec::new();
    for day in calendar::days(from, to) {
        let key = day.to_string();
        let daily = metrics.resolve(&key);
        let rest = match &mut history {
            Some(history) => history.score(day, &daily).await?,
            None => None,
        };
        points.push(RecoveryPoint::new(key, &daily, rest));
    }
    Ok(points)
}

pub async fn recovery_day(pool: &SqlitePool, day: CalendarDay) -> Result<RecoveryDay> {
    let mut nights = Nights::load(pool, day, day).await?;
    let Night { sleep, daily, noop } = nights.take(day)?;
    let (journal, journal_coverage, rest) = match nights.installation.as_ref() {
        Some(installation) => (
            journal_entries(pool, installation, day).await?,
            SyncRange::load(pool, Some(installation), &[Stream::Journal], day, day)
                .await?
                .coverage(Stream::Journal, day),
            rest::History::new(pool, installation, day)
                .score(day, &daily)
                .await?,
        ),
        None => (Vec::new(), Coverage::Unknown, None),
    };
    let point = RecoveryPoint::new(day.to_string(), &daily, rest);
    Ok(RecoveryDay {
        day: point.day,
        time_zone: TIME_ZONE_NAME,
        day_start: calendar::iso(day.start()),
        day_end: calendar::iso(day.end()),
        sleep,
        resting_hr: Measurement::new(daily.resting_hr, BEATS_PER_MINUTE),
        hrv_rmssd: Measurement::new(daily.avg_hrv, MILLISECONDS),
        skin_temp_deviation: point.skin_temp_deviation,
        respiratory_rate: point.respiratory_rate,
        spo2: Measurement::new(daily.spo2_pct, PERCENT),
        steps: point.steps,
        derived_scores: point.derived_scores,
        journal,
        noop: noop.map_coverage(|night| RecoveryCoverage {
            night,
            journal: journal_coverage,
        }),
    })
}

pub(super) struct Nights {
    installation: Option<Installation>,
    sync: SyncRange,
    metrics: DailyMetrics,
    sessions: BTreeMap<CalendarDay, Vec<SessionRow>>,
}

impl Nights {
    pub async fn load(pool: &SqlitePool, from: CalendarDay, to: CalendarDay) -> Result<Self> {
        let installation = noop_source::active_installation(pool).await?;
        let current = installation.as_ref();
        let (sync, mut metrics, sessions) = tokio::try_join!(
            SyncRange::load(pool, current, &RECOVERY_STREAMS, from, to),
            DailyMetrics::load(pool, current, from, to, false),
            sleep_sessions(pool, current, from, to),
        )?;
        for (day, rows) in &sessions {
            if rows
                .iter()
                .any(|session| session.namespace == Namespace::Computed && session.user_edited)
            {
                metrics.mark_edited(*day);
            }
        }
        Ok(Self {
            installation,
            sync,
            metrics,
            sessions,
        })
    }

    pub fn take(&mut self, day: CalendarDay) -> Result<Night> {
        let daily = self.metrics.resolve(&day.to_string());
        let sessions =
            noop_merge::merge_sleep_sessions(self.sessions.remove(&day).unwrap_or_default())
                .iter()
                .map(sleep_session)
                .collect::<Result<_>>()?;
        Ok(Night {
            sleep: sleep(&daily, sessions),
            daily,
            noop: NoopSync::new(
                self.installation.as_ref(),
                self.sync.last_push_at,
                day_sync(&self.sync, day),
            ),
        })
    }
}

pub(super) fn day_sync(sync: &SyncRange, day: CalendarDay) -> DaySync<NoopCoverage> {
    DaySync {
        freshness: sync.day(day).freshness,
        coverage: NoopCoverage {
            daily_metrics: sync.coverage(Stream::DailyMetric, day),
            sleep_sessions: sync.coverage(Stream::SleepSession, day),
        },
    }
}

fn sleep(daily: &ResolvedDaily, sessions: Vec<SleepSession>) -> Sleep {
    Sleep {
        total: Measurement::new(daily.total_sleep_min, MINUTES),
        deep: Measurement::new(daily.deep_min, MINUTES),
        rem: Measurement::new(daily.rem_min, MINUTES),
        light: Measurement::new(daily.light_min, MINUTES),
        efficiency: Measurement::new(daily.efficiency, FRACTION),
        disturbances: Measurement::new(daily.disturbances, COUNT),
        sessions,
    }
}

#[derive(Default)]
struct DailyInput {
    imported: Option<DailyRow>,
    computed: Option<DailyRow>,
    edited: bool,
    estimated_steps: Option<i64>,
}

#[derive(Default)]
pub(super) struct DailyMetrics(BTreeMap<String, DailyInput>);

impl DailyMetrics {
    pub async fn load(
        pool: &SqlitePool,
        installation: Option<&Installation>,
        from: CalendarDay,
        to: CalendarDay,
        read_edits: bool,
    ) -> Result<Self> {
        #[derive(sqlx::FromRow)]
        struct Record {
            day: String,
            #[sqlx(rename = "device_id", try_from = "String")]
            namespace: Namespace,
            #[sqlx(flatten)]
            metrics: DailyRow,
        }

        let mut days = Self::default();
        let Some(installation) = installation else {
            return Ok(days);
        };
        let records: Vec<Record> = sqlx::query_as(
            "SELECT day, device_id, total_sleep_min, efficiency, deep_min, rem_min, light_min, \
                    disturbances, resting_hr, avg_hrv, recovery, strain, skin_temp_dev_c, \
                    resp_rate_bpm, spo2_pct, steps \
             FROM daily_metric WHERE source_id = ? AND device_id IN (?, ?) AND day BETWEEN ? AND ?",
        )
        .bind(&installation.source_id)
        .bind(IMPORTED_DEVICE_ID)
        .bind(COMPUTED_DEVICE_ID)
        .bind(from.to_string())
        .bind(to.to_string())
        .fetch_all(pool)
        .await?;
        for record in records {
            let day = days.0.entry(record.day).or_default();
            match record.namespace {
                Namespace::Imported => day.imported = Some(record.metrics),
                Namespace::Computed => day.computed = Some(record.metrics),
            }
        }
        let estimates = sqlx::query_as::<_, (String, i64)>(
            "SELECT day, steps FROM step_estimate WHERE source_id IN (?, ?) AND day BETWEEN ? AND ? \
             AND steps IS NOT NULL AND (valid_until IS NULL OR valid_until >= unixepoch()) \
             AND (source_id = ? OR day < ?) ORDER BY source_id = ? DESC",
        )
        .bind(&installation.source_id)
        .bind(&installation.previous_steps)
        .bind(from.to_string())
        .bind(to.to_string())
        .bind(&installation.source_id)
        .bind(CalendarDay::today().to_string())
        .bind(&installation.source_id)
        .fetch_all(pool)
        .await?;
        for (day, steps) in estimates {
            days.0
                .entry(day)
                .or_default()
                .estimated_steps
                .get_or_insert(steps);
        }
        if read_edits {
            let edits: Vec<i64> = sqlx::query_scalar(
                "SELECT end_ts FROM sleep_session WHERE source_id = ? AND device_id = ? \
                 AND end_ts >= ? AND end_ts < ? AND user_edited = 1",
            )
            .bind(&installation.source_id)
            .bind(COMPUTED_DEVICE_ID)
            .bind(from.start().timestamp())
            .bind(to.end().timestamp())
            .fetch_all(pool)
            .await?;
            for ts in edits {
                days.mark_edited(CalendarDay::from_timestamp(ts)?);
            }
        }
        Ok(days)
    }

    fn mark_edited(&mut self, day: CalendarDay) {
        if let Some(record) = self.0.get_mut(&day.to_string()) {
            record.edited = true;
        }
    }

    pub fn resolve(&self, day: &str) -> ResolvedDaily {
        match self.0.get(day) {
            Some(row) => {
                let mut daily = noop_merge::merge_daily(
                    row.imported.as_ref(),
                    row.computed.as_ref(),
                    row.edited,
                );
                daily.estimated_steps = row.estimated_steps;
                daily
            }
            None => noop_merge::merge_daily(None, None, false),
        }
    }
}

async fn sleep_sessions(
    pool: &SqlitePool,
    installation: Option<&Installation>,
    from: CalendarDay,
    to: CalendarDay,
) -> Result<BTreeMap<CalendarDay, Vec<SessionRow>>> {
    let Some(installation) = installation else {
        return Ok(BTreeMap::new());
    };
    let records: Vec<SessionRow> = sqlx::query_as(
        "SELECT device_id, start_ts, end_ts, efficiency, resting_hr, avg_hrv, stages_json, \
                user_edited, start_ts_adjusted, staging_sparse \
         FROM sleep_session \
         WHERE source_id = ? AND device_id IN (?, ?) AND end_ts >= ? AND end_ts < ? \
         ORDER BY device_id, start_ts LIMIT ?",
    )
    .bind(&installation.source_id)
    .bind(IMPORTED_DEVICE_ID)
    .bind(COMPUTED_DEVICE_ID)
    .bind(from.start().timestamp())
    .bind(to.end().timestamp())
    .bind((from.days_until(to) + 1) * MAX_SLEEP_SESSIONS as i64 + 1)
    .fetch_all(pool)
    .await?;
    let mut sessions: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for record in records {
        let day = CalendarDay::from_timestamp(record.end_ts)?;
        let rows = sessions.entry(day).or_default();
        if rows.len() == MAX_SLEEP_SESSIONS {
            return Err(AppError::Unprocessable(format!(
                "The Sleep Night waking on {day} has more than {MAX_SLEEP_SESSIONS} sleep sessions; \
                 refusing to return a truncated night"
            )));
        }
        rows.push(record);
    }
    Ok(sessions)
}

async fn journal_entries(
    pool: &SqlitePool,
    installation: &Installation,
    day: CalendarDay,
) -> Result<Vec<JournalEntry>> {
    let mut entries: Vec<JournalEntry> = sqlx::query_as(
        "SELECT question, answered_yes, numeric_value, notes, device_id FROM journal \
         WHERE source_id = ? AND day = ? LIMIT ?",
    )
    .bind(&installation.source_id)
    .bind(day.to_string())
    .bind(MAX_JOURNAL_ROWS as i64 + 1)
    .fetch_all(pool)
    .await?;
    if entries.len() > MAX_JOURNAL_ROWS {
        return Err(AppError::Unprocessable(format!(
            "More than {MAX_JOURNAL_ROWS} Journal Entry rows are logged against {day}; \
             refusing to return a truncated journal"
        )));
    }
    entries.sort_by(|a, b| {
        a.question.cmp(&b.question).then_with(|| {
            noop_merge::journal_precedence(&a.source)
                .cmp(&noop_merge::journal_precedence(&b.source))
        })
    });
    entries.dedup_by(|later, kept| later.question == kept.question);
    Ok(entries)
}

fn sleep_session(session: &SessionRow) -> Result<SleepSession> {
    let start = session.effective_start_ts();
    Ok(SleepSession {
        start: calendar::iso_from_unix(start)?,
        end: calendar::iso_from_unix(session.end_ts)?,
        detected_start: calendar::iso_from_unix(session.start_ts)?,
        duration_min: (session.end_ts - start) as f64 / 60.0,
        stage_min: session
            .stages_json
            .as_deref()
            .and_then(noop_merge::stage_minutes),
        stages: sleep_stages(session, start)?,
        efficiency_fraction: session.efficiency,
        resting_hr_bpm: session.resting_hr,
        hrv_rmssd_ms: session.avg_hrv,
        user_edited: session.user_edited,
        staging_sparse: session.staging_sparse,
        source: session.namespace.device_id(),
    })
}

fn sleep_stages(session: &SessionRow, start: i64) -> Result<Option<Vec<SleepStage>>> {
    let Some(segments) = session
        .stages_json
        .as_deref()
        .and_then(|json| noop_merge::stage_segments(json, start, session.end_ts))
    else {
        return Ok(None);
    };
    segments
        .into_iter()
        .map(|segment| {
            Ok(SleepStage {
                start: calendar::iso_from_unix(segment.start)?,
                end: calendar::iso_from_unix(segment.end)?,
                stage: segment.stage,
            })
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}
