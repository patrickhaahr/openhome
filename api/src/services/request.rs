use chrono::{Datelike, NaiveDate};
use serde::Deserialize;

pub(crate) fn parse_request_id(value: &str) -> Result<String, String> {
    text(value, "request_id", 128)
}

pub(crate) fn text(value: &str, field: &str, max: usize) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(format!(
            "{field} must contain 1-{max} characters without control characters"
        ));
    }
    Ok(value.to_owned())
}

pub(crate) fn calendar_date(value: &str, field: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .filter(|day| (1..=9999).contains(&day.year()) && day.to_string() == value)
        .ok_or_else(|| {
            format!("{field} must be a real calendar date in YYYY-MM-DD (years 0001-9999)")
        })
}

#[derive(Debug, Default)]
pub enum Patch<T> {
    #[default]
    Missing,
    Value(Option<T>),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Option::<T>::deserialize(deserializer).map(Self::Value)
    }
}

impl<T> Patch<T> {
    pub(crate) const fn supplied(&self) -> bool {
        matches!(self, Self::Value(_))
    }

    pub(crate) fn into_parts(self) -> (bool, Option<T>) {
        match self {
            Self::Missing => (false, None),
            Self::Value(value) => (true, value),
        }
    }

    pub(crate) fn non_null<E>(
        self,
        field: &str,
        invalid: impl FnOnce(String) -> E,
    ) -> Result<Option<T>, E> {
        match self {
            Self::Missing => Ok(None),
            Self::Value(Some(value)) => Ok(Some(value)),
            Self::Value(None) => Err(invalid(format!("{field} cannot be null"))),
        }
    }
}
