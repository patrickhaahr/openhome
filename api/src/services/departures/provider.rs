use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Europe::Copenhagen;
use serde::Deserialize;
use serde_json::Value;

use super::{Board, Departure, Stop, StopId};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProviderDeparture {
    planned_time: String,
    time: String,
    line: String,
    destination: String,
    stop_name: Option<String>,
}

impl ProviderDeparture {
    fn departure(&self) -> Option<Departure> {
        let line = self.line.trim();
        let destination = self.destination.trim();
        if line.is_empty() || destination.is_empty() {
            return None;
        }
        Some(Departure {
            line: line.to_owned(),
            destination: destination.to_owned(),
            planned_at: parse_local(&self.planned_time)?,
            expected_at: parse_local(&self.time)?,
        })
    }
}

fn parse_local(value: &str) -> Option<DateTime<Utc>> {
    let naive = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f").ok()?;
    Some(
        Copenhagen
            .from_local_datetime(&naive)
            .earliest()?
            .with_timezone(&Utc),
    )
}

pub(super) fn parse_board(
    body: &[u8],
    stop: StopId,
    fetched_at: DateTime<Utc>,
) -> Result<Board, ()> {
    let rows: Vec<Value> = serde_json::from_slice(body).map_err(|_| ())?;
    let row_count = rows.len();
    let mut name = None;
    let mut departures = Vec::new();
    for row in rows {
        let Ok(row) = serde_json::from_value::<ProviderDeparture>(row) else {
            continue;
        };
        let Some(departure) = row.departure() else {
            continue;
        };
        if name.is_none() {
            name = row
                .stop_name
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty());
        }
        departures.push(departure);
    }
    if row_count > 0 && departures.is_empty() {
        return Err(());
    }
    departures.sort_by_key(|departure| departure.expected_at);
    Ok(Board {
        stop: Stop { id: stop, name },
        fetched_at,
        departures,
    })
}
