mod bluetooth;
mod composition;

pub use composition::Composition;
#[cfg(test)]
mod tests;

use anyhow::{Result, ensure};
use chrono::{DateTime, Utc};
use sqlx::SqlitePool;
use std::{ops::RangeInclusive, time::Duration};

use super::training::calendar::TIME_ZONE;

struct Scale {
    address: bluer::Address,
    user_id: [u8; 8],
    range: RangeInclusive<u32>,
    clear_after_import: bool,
}

impl Scale {
    fn parse(value: &str) -> Result<Self> {
        let (address, user, min, max): (String, String, u32, u32) = serde_json::from_str(value)?;
        ensure!(min > 0 && min <= max && max <= 180_000);
        ensure!(user.len() == 16 && user.bytes().all(|c| c.is_ascii_hexdigit()));
        Ok(Self {
            address: address.parse()?,
            user_id: u64::from_str_radix(&user, 16)?.to_be_bytes(),
            range: min..=max,
            clear_after_import: std::env::var("BF700_CLEAR_AFTER_IMPORT").as_deref() == Ok("true"),
        })
    }
}

pub async fn backfill(db: &SqlitePool) -> Result<()> {
    let mut tx = db.begin().await?;
    let rows = sqlx::query_as::<_, (i64, Vec<u8>)>(
        "SELECT id, bf700_sample FROM body_weight WHERE bf700_sample IS NOT NULL AND bf700_composition IS NULL",
    ).fetch_all(&mut *tx).await?;
    for (id, raw) in rows {
        let reading = composition::decode(raw.as_slice().try_into()?);
        sqlx::query("UPDATE body_weight SET bf700_composition = ? WHERE id = ?")
            .bind(sqlx::types::Json(reading))
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub fn start(db: SqlitePool) {
    let Ok(value) = std::env::var("BF700_BINDING") else {
        return;
    };
    if value.is_empty() {
        return;
    }
    let Ok(scale) = Scale::parse(&value) else {
        tracing::error!("Invalid BF700_BINDING, scale sync disabled");
        return;
    };
    tokio::spawn(async move {
        loop {
            let delay = match bluetooth::sync(&scale, &db).await {
                Ok(changed) => {
                    tracing::info!(changed, "BF700 sync complete");
                    300
                }
                Err(error) => {
                    if error.is::<sqlx::Error>() {
                        tracing::error!("BF700 database write failed");
                    } else {
                        tracing::debug!("BF700 unavailable or transfer incomplete");
                    }
                    30
                }
            };
            tokio::time::sleep(Duration::from_secs(delay)).await;
        }
    });
}

async fn import(
    db: &SqlitePool,
    samples: &[[u8; 22]],
    range: RangeInclusive<u32>,
    now: DateTime<Utc>,
) -> Result<u64> {
    if samples.is_empty() {
        return Ok(0);
    }
    let mut daily = std::collections::BTreeMap::new();
    for sample in samples {
        let stamp = i64::from(u32::from_be_bytes(sample[..4].try_into()?) & 0x7fff_ffff);
        let grams = u32::from(u16::from_be_bytes([sample[4], sample[5]])) * 50;
        if !(946_684_800..=now.timestamp()).contains(&stamp) || !range.contains(&grams) {
            continue;
        }
        let date = DateTime::from_timestamp_secs(stamp)
            .expect("31-bit seconds fit in chrono")
            .with_timezone(&TIME_ZONE)
            .date_naive();
        let entry = daily.entry(date).or_insert((stamp, grams, sample));
        if stamp > entry.0 {
            *entry = (stamp, grams, sample);
        }
    }
    let mut tx = db.begin().await?;
    let payload = samples.as_flattened();
    sqlx::query("INSERT INTO bf700_transfers (payload) VALUES (?) ON CONFLICT(payload) DO NOTHING")
        .bind(payload)
        .execute(&mut *tx)
        .await?;
    let mut changed = 0;
    for (date, (stamp, grams, sample)) in daily {
        let composition = sqlx::types::Json(composition::decode(sample));
        changed += sqlx::query(
            "INSERT INTO body_weight (date, weight_kg, bf700_measured_at, bf700_sample, bf700_composition)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(date) DO UPDATE SET
                weight_kg = excluded.weight_kg,
                bf700_measured_at = excluded.bf700_measured_at,
                bf700_sample = excluded.bf700_sample,
                bf700_composition = excluded.bf700_composition
             WHERE body_weight.bf700_measured_at < excluded.bf700_measured_at",
        )
        .bind(date.to_string())
        .bind(f64::from(grams) / 1000.0)
        .bind(stamp)
        .bind(sample.as_slice())
        .bind(&composition)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        let verified = sqlx::query_scalar::<_, i64>(
            "SELECT EXISTS(SELECT 1 FROM body_weight WHERE date = ?
              AND (bf700_measured_at IS NULL OR bf700_measured_at > ?
                   OR (bf700_measured_at = ? AND bf700_sample = ? AND weight_kg = ? AND bf700_composition = ?)))",
        )
        .bind(date.to_string())
        .bind(stamp)
        .bind(stamp)
        .bind(sample.as_slice())
        .bind(f64::from(grams) / 1000.0)
        .bind(&composition)
        .fetch_one(&mut *tx)
        .await?;
        ensure!(verified == 1, "Missing imported BF700 measurement");
    }
    tx.commit().await?;
    let saved =
        sqlx::query_scalar::<_, Vec<u8>>("SELECT payload FROM bf700_transfers WHERE payload = ?")
            .bind(payload)
            .fetch_one(db)
            .await?;
    ensure!(saved == payload, "Incomplete BF700 backup");
    Ok(changed)
}
