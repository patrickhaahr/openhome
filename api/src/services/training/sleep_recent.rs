use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::Result;

use super::calendar::{self, CalendarDay, TIME_ZONE_NAME};
use super::noop_source::NoopSync;
use super::recovery::{self, NoopCoverage, Sleep};

#[derive(Debug, Serialize)]
pub struct RecentSleepNights {
    pub time_zone: &'static str,
    pub nights: Vec<SleepNight>,
}

#[derive(Debug, Serialize)]
pub struct SleepNight {
    pub wake_day: String,
    pub wake_day_start: String,
    pub wake_day_end: String,
    pub sleep: Sleep,
    pub noop: NoopSync<NoopCoverage>,
}

pub async fn recent_sleep_nights(pool: &SqlitePool, count: u8) -> Result<RecentSleepNights> {
    let mut day = CalendarDay::today();
    let from = day
        .checked_sub_days(u64::from(count.saturating_sub(1)))
        .expect("recent days are representable");
    let mut history = recovery::Nights::load(pool, from, day).await?;
    let mut nights = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let night = history.take(day)?;
        nights.push(SleepNight {
            wake_day: day.to_string(),
            wake_day_start: calendar::iso(day.start()),
            wake_day_end: calendar::iso(day.end()),
            sleep: night.sleep,
            noop: night.noop,
        });
        day = day.previous();
    }
    Ok(RecentSleepNights {
        time_zone: TIME_ZONE_NAME,
        nights,
    })
}
