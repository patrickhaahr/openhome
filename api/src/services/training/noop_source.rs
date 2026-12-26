use std::collections::BTreeMap;

use chrono::{DateTime, SecondsFormat, Utc};
use futures_util::future::try_join_all;
use serde::Serialize;
use sqlx::SqlitePool;

use super::calendar::{self, CalendarDay};

pub const IMPORTED_DEVICE_ID: &str = "my-whoop";
pub const COMPUTED_DEVICE_ID: &str = "my-whoop-noop";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    DailyMetric,
    SleepSession,
    Workout,
    Journal,
}

impl Stream {
    const fn name(self) -> &'static str {
        match self {
            Self::DailyMetric => "dailyMetric",
            Self::SleepSession => "sleepSession",
            Self::Workout => "workout",
            Self::Journal => "journal",
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Installation {
    receiver_state_id: String,
    pub source_id: String,
    pub(super) previous_steps: Option<String>,
}

pub async fn active_installation(pool: &SqlitePool) -> crate::error::Result<Option<Installation>> {
    Ok(sqlx::query_as(
        "SELECT l.receiver_state_id, l.source_id, h.previous_source_id AS previous_steps \
         FROM (SELECT b.receiver_state_id, b.source_id FROM batch_ledger b \
               JOIN receiver_state r ON r.id = 1 AND r.receiver_state_id = b.receiver_state_id \
               WHERE b.device_id IN (?, ?) ORDER BY b.accepted_at DESC LIMIT 1) l \
         LEFT JOIN step_history h USING (receiver_state_id, source_id)",
    )
    .bind(IMPORTED_DEVICE_ID)
    .bind(COMPUTED_DEVICE_ID)
    .fetch_optional(pool)
    .await?)
}

async fn stream_devices(
    pool: &SqlitePool,
    installation: &Installation,
    stream: Stream,
) -> anyhow::Result<Vec<String>> {
    match stream {
        Stream::DailyMetric | Stream::SleepSession => Ok(vec![
            IMPORTED_DEVICE_ID.to_owned(),
            COMPUTED_DEVICE_ID.to_owned(),
        ]),
        Stream::Workout => Ok(sqlx::query_scalar(
            "SELECT ? AS device_id UNION SELECT ? \
             UNION SELECT device_id FROM workout WHERE source_id = ? \
             UNION SELECT device_id FROM replacement \
             WHERE receiver_state_id = ? AND source_id = ? AND stream = 'workout'",
        )
        .bind(IMPORTED_DEVICE_ID)
        .bind(COMPUTED_DEVICE_ID)
        .bind(&installation.source_id)
        .bind(&installation.receiver_state_id)
        .bind(&installation.source_id)
        .fetch_all(pool)
        .await?),
        Stream::Journal => Ok(sqlx::query_scalar(
            "SELECT device_id FROM journal WHERE source_id = ? \
             UNION SELECT device_id FROM replacement \
             WHERE receiver_state_id = ? AND source_id = ? AND stream = 'journal'",
        )
        .bind(&installation.source_id)
        .bind(&installation.receiver_state_id)
        .bind(&installation.source_id)
        .fetch_all(pool)
        .await?),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Freshness {
    Confirmed,
    Partial,
    Unconfirmed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    Covered,
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct DaySync<C> {
    pub freshness: Freshness,
    pub coverage: C,
}

#[derive(Debug, Serialize)]
pub struct NoopSync<C> {
    pub installation_id: Option<String>,
    pub imported_device_id: &'static str,
    pub computed_device_id: &'static str,
    pub last_push_at: Option<String>,
    pub freshness: Freshness,
    pub coverage: C,
}

impl<C> NoopSync<C> {
    pub fn new(
        installation: Option<&Installation>,
        last_push_at: Option<DateTime<Utc>>,
        DaySync {
            freshness,
            coverage,
        }: DaySync<C>,
    ) -> Self {
        Self {
            installation_id: installation.map(|i| i.source_id.clone()),
            imported_device_id: IMPORTED_DEVICE_ID,
            computed_device_id: COMPUTED_DEVICE_ID,
            last_push_at: last_push_at.map(calendar::iso),
            freshness,
            coverage,
        }
    }

    pub fn map_coverage<D>(self, f: impl FnOnce(C) -> D) -> NoopSync<D> {
        NoopSync {
            installation_id: self.installation_id,
            imported_device_id: self.imported_device_id,
            computed_device_id: self.computed_device_id,
            last_push_at: self.last_push_at,
            freshness: self.freshness,
            coverage: f(self.coverage),
        }
    }
}

#[derive(Default)]
pub struct SyncRange {
    pub last_push_at: Option<DateTime<Utc>>,
    streams: Vec<StreamWindows>,
}

struct StreamWindows {
    stream: Stream,
    last_push_at: Option<DateTime<Utc>>,
    devices: Vec<Device>,
}

#[derive(Default)]
struct Device {
    latest: Option<String>,
    windows: Vec<Window>,
}

struct Window {
    start: i64,
    end: i64,
    accepted: String,
}

impl SyncRange {
    pub async fn load(
        pool: &SqlitePool,
        installation: Option<&Installation>,
        streams: &[Stream],
        from: CalendarDay,
        to: CalendarDay,
    ) -> crate::error::Result<Self> {
        let Some(installation) = installation else {
            return Ok(Self::default());
        };
        let streams = try_join_all(
            streams
                .iter()
                .map(|&stream| StreamWindows::load(pool, installation, stream, from, to)),
        )
        .await?;
        let last_push_at = streams.iter().map(|s| s.last_push_at).min().flatten();
        Ok(Self {
            last_push_at,
            streams,
        })
    }

    pub fn coverage(&self, stream: Stream, day: CalendarDay) -> Coverage {
        if self
            .streams
            .iter()
            .any(|s| s.stream == stream && s.covers(day, ""))
        {
            Coverage::Covered
        } else {
            Coverage::Unknown
        }
    }

    pub fn day(&self, day: CalendarDay) -> DaySync<Coverage> {
        if !self.streams.is_empty() {
            for (since, freshness) in [
                (Some(day.end()), Freshness::Confirmed),
                (Some(day.start()), Freshness::Partial),
                (None, Freshness::Unconfirmed),
            ] {
                let cutoff = since
                    .map(|at| at.to_rfc3339_opts(SecondsFormat::Millis, true))
                    .unwrap_or_default();
                if self.streams.iter().all(|s| s.covers(day, &cutoff)) {
                    return DaySync {
                        freshness,
                        coverage: Coverage::Covered,
                    };
                }
            }
        }
        DaySync {
            freshness: if self.last_push_at.is_some_and(|at| at < day.start()) {
                Freshness::Unconfirmed
            } else {
                Freshness::Unknown
            },
            coverage: Coverage::Unknown,
        }
    }
}

impl Stream {
    const fn selector(self) -> &'static str {
        match self {
            Self::DailyMetric | Self::Journal => "day",
            Self::SleepSession | Self::Workout => "startTs",
        }
    }

    fn start(self, day: CalendarDay) -> i64 {
        match self {
            Self::SleepSession => day.previous(),
            _ => day,
        }
        .start()
        .timestamp()
    }

    fn boundary(self, value: &str) -> anyhow::Result<i64> {
        match self {
            Self::DailyMetric | Self::Journal => CalendarDay::parse(value)
                .map(|day| day.start().timestamp())
                .ok_or_else(|| anyhow::anyhow!("Invalid NOOP day boundary: {value}")),
            Self::SleepSession | Self::Workout => Ok(value.parse()?),
        }
    }
}

impl StreamWindows {
    async fn load(
        pool: &SqlitePool,
        installation: &Installation,
        stream: Stream,
        from: CalendarDay,
        to: CalendarDay,
    ) -> anyhow::Result<Self> {
        #[derive(sqlx::FromRow)]
        struct Record {
            device_id: String,
            start: Option<String>,
            end: Option<String>,
            accepted: String,
        }

        let mut devices: BTreeMap<_, _> = stream_devices(pool, installation, stream)
            .await?
            .into_iter()
            .map(|id| (id, Device::default()))
            .collect();
        let records: Vec<Record> = sqlx::query_as(
            "WITH applied AS ( \
                 SELECT r.device_id, r.start_inclusive, r.end_exclusive, l.accepted_at, \
                        r.selector = ? AND CASE r.selector \
                            WHEN 'day' THEN r.start_inclusive <= ? AND r.end_exclusive > ? \
                            WHEN 'startTs' THEN CAST(r.start_inclusive AS INTEGER) < ? \
                                            AND CAST(r.end_exclusive AS INTEGER) > ? \
                        END AS overlaps_range \
                 FROM replacement r \
                 CROSS JOIN replacement_part p USING (receiver_state_id, source_id, device_id, replacement_id) \
                 CROSS JOIN batch_ledger l USING (receiver_state_id, source_id, device_id, batch_id) \
                 WHERE r.receiver_state_id = ? AND r.source_id = ? AND r.stream = ? AND r.state = 'applied' \
             ) \
             SELECT device_id, CASE WHEN overlaps_range THEN start_inclusive END AS start, \
                    CASE WHEN overlaps_range THEN end_exclusive END AS end, MAX(accepted_at) AS accepted \
             FROM applied GROUP BY device_id, start, end",
        )
        .bind(stream.selector())
        .bind(to.to_string())
        .bind(from.to_string())
        .bind(to.end().timestamp())
        .bind(stream.start(from))
        .bind(&installation.receiver_state_id)
        .bind(&installation.source_id)
        .bind(stream.name())
        .fetch_all(pool)
        .await?;
        for record in records {
            let Some(device) = devices.get_mut(&record.device_id) else {
                continue;
            };
            if device
                .latest
                .as_ref()
                .is_none_or(|latest| latest < &record.accepted)
            {
                device.latest = Some(record.accepted.clone());
            }
            if let (Some(start), Some(end)) = (record.start, record.end) {
                device.windows.push(Window {
                    start: stream.boundary(&start)?,
                    end: stream.boundary(&end)?,
                    accepted: record.accepted,
                });
            }
        }
        let mut devices: Vec<_> = devices.into_values().collect();
        for device in &mut devices {
            device.windows.sort_unstable_by_key(|window| window.start);
        }
        let last_push_at = if stream == Stream::Journal {
            None
        } else {
            Self::last_push_at(&devices)?
        };
        Ok(Self {
            stream,
            last_push_at,
            devices,
        })
    }

    fn last_push_at(devices: &[Device]) -> anyhow::Result<Option<DateTime<Utc>>> {
        let mut oldest = None;
        for device in devices {
            let Some(latest) = &device.latest else {
                return Ok(None);
            };
            let at = DateTime::parse_from_rfc3339(latest)?.to_utc();
            oldest = Some(oldest.map_or(at, |old: DateTime<Utc>| old.min(at)));
        }
        Ok(oldest)
    }

    fn covers(&self, day: CalendarDay, since: &str) -> bool {
        let from = self.stream.start(day);
        let to = day.end().timestamp();
        !self.devices.is_empty()
            && self.devices.iter().all(|device| {
                let mut reached = from;
                for window in &device.windows {
                    if window.start > reached {
                        return false;
                    }
                    if window.accepted.as_str() >= since {
                        reached = reached.max(window.end);
                        if reached >= to {
                            return true;
                        }
                    }
                }
                false
            })
    }
}

#[cfg(test)]
mod tests {
    use sqlx::sqlite::SqlitePoolOptions;

    use super::*;
    use crate::services::noop_push;

    #[tokio::test]
    async fn the_newest_installation_is_found_without_reading_every_batch() -> anyhow::Result<()> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        noop_push::initialize(&pool).await?;
        sqlx::query(
            "WITH RECURSIVE batch(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM batch WHERE n < 5000) \
             INSERT INTO batch_ledger \
             SELECT receiver_state_id, iif(n = 5000, 'new-phone', 'old-phone'), ?, 'batch-' || n, \
                    'hrSample', x'00', '{}', strftime('%Y-%m-%dT%H:%M:%fZ', n, 'unixepoch') \
             FROM batch, receiver_state",
        )
        .bind(IMPORTED_DEVICE_ID)
        .execute(&pool)
        .await?;
        let fewer_steps_than_batches = 1_000;
        pool.acquire()
            .await?
            .lock_handle()
            .await?
            .set_progress_handler(fewer_steps_than_batches, || false);

        let installation = active_installation(&pool).await?;

        assert_eq!(
            installation.map(|found| found.source_id).as_deref(),
            Some("new-phone")
        );
        Ok(())
    }
}
