use std::time::Duration;

use futures_util::TryStreamExt;
use sqlx::SqlitePool;

use super::CalendarDay;
use super::noop_source::{IMPORTED_DEVICE_ID, active_installation};
use super::step_motion::{Motion, estimate};

pub async fn start(pool: SqlitePool, configured: Option<String>) -> anyhow::Result<()> {
    let Some(value) = configured else {
        sqlx::query("DELETE FROM step_estimate")
            .execute(&pool)
            .await?;
        return Ok(());
    };
    let mut estimator = Estimator::new(value.trim().parse()?)?;
    sqlx::query("DELETE FROM step_estimate WHERE coefficient IS NOT ?")
        .bind(estimator.coefficient)
        .execute(&pool)
        .await?;
    tokio::spawn(async move {
        loop {
            match estimator.refresh(&pool).await {
                Ok(0) => (),
                Ok(days) => tracing::info!(days, "Refreshed motion step estimates"),
                Err(error) => tracing::warn!(%error, "Cannot refresh motion step estimates"),
            }
            tokio::time::sleep(Duration::from_secs(300)).await;
        }
    });
    Ok(())
}

pub struct Estimator {
    coefficient: f64,
    indexed_sources: Vec<String>,
}

impl Estimator {
    pub fn new(coefficient: f64) -> anyhow::Result<Self> {
        anyhow::ensure!(
            coefficient.is_finite() && coefficient > 0.0,
            "Invalid NOOP_STEPS_PER_MOTION"
        );
        Ok(Self {
            coefficient,
            indexed_sources: Vec::new(),
        })
    }

    pub async fn refresh(&mut self, pool: &SqlitePool) -> anyhow::Result<usize> {
        let Some(installation) = active_installation(pool).await? else {
            return Ok(0);
        };
        let sources = std::iter::once(installation.source_id)
            .chain(installation.previous_steps)
            .collect::<Vec<_>>();
        let mut changed = 0;
        for source in &sources {
            if !self.indexed_sources.contains(source) {
                index_history(pool, source).await?;
            }
            changed += self.refresh_source(pool, source).await?;
        }
        self.indexed_sources = sources;
        Ok(changed)
    }

    async fn refresh_source(&self, pool: &SqlitePool, source: &str) -> anyhow::Result<usize> {
        let pending: Vec<(String, i64)> = sqlx::query_as(
            "SELECT day, revision FROM step_estimate WHERE source_id = ? AND coefficient IS NOT ? \
             AND day <= ? ORDER BY day DESC",
        )
        .bind(source)
        .bind(self.coefficient)
        .bind(CalendarDay::today().to_string())
        .fetch_all(pool)
        .await?;
        let mut changed = 0;
        for (key, revision) in pending {
            let Some(day) = CalendarDay::parse(&key) else {
                continue;
            };
            let (steps, valid_until) = day_steps(pool, source, day, self.coefficient).await?;
            let write = sqlx::query(
                "UPDATE step_estimate SET coefficient = ?, steps = ?, valid_until = ? \
                 WHERE source_id = ? AND day = ? AND revision = ?",
            )
            .bind(self.coefficient)
            .bind(steps)
            .bind(valid_until)
            .bind(source)
            .bind(key)
            .bind(revision)
            .execute(pool)
            .await?;
            changed += usize::from(write.rows_affected() != 0);
        }
        Ok(changed)
    }
}

async fn index_history(pool: &SqlitePool, source: &str) -> anyhow::Result<()> {
    let mut before = CalendarDay::today().end().timestamp();
    loop {
        let ts = sqlx::query_scalar::<_, i64>(
            "SELECT ts FROM gravity_sample WHERE source_id = ? AND device_id = ? \
             AND ts >= 0 AND ts < ? ORDER BY ts DESC LIMIT 1",
        )
        .bind(source)
        .bind(IMPORTED_DEVICE_ID)
        .bind(before)
        .fetch_optional(pool)
        .await?;
        let Some(ts) = ts else { return Ok(()) };
        let day = CalendarDay::from_timestamp(ts)?;
        before = day.start().timestamp();
        sqlx::query(
            "INSERT INTO step_estimate(source_id, day) VALUES(?, ?) ON CONFLICT DO NOTHING",
        )
        .bind(source)
        .bind(day.to_string())
        .execute(pool)
        .await?;
    }
}

async fn day_steps(
    pool: &SqlitePool,
    source: &str,
    day: CalendarDay,
    coefficient: f64,
) -> anyhow::Result<(Option<i64>, Option<i64>)> {
    let start = day.start().timestamp();
    let end = day.end().timestamp();
    let mut motion = Motion::default();
    let mut count = 0_i64;
    for hour in (start..end).step_by(3600) {
        let mut rows = sqlx::query_as::<_, (f64, f64, f64)>(
            "SELECT x, y, z FROM gravity_sample WHERE source_id = ? AND device_id = ? \
             AND ts >= ? AND ts < ? ORDER BY ts",
        )
        .bind(source)
        .bind(IMPORTED_DEVICE_ID)
        .bind(hour)
        .bind((hour + 3600).min(end))
        .fetch(pool);
        while let Some((x, y, z)) = rows.try_next().await? {
            motion.push(x, y, z);
            count += 1;
        }
    }
    let covered_until = start + count * 4 / 3;
    let valid_until = (covered_until < end).then_some(covered_until);
    Ok((estimate(motion.total(), coefficient), valid_until))
}
