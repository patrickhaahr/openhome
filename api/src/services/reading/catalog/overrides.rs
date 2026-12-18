use super::super::Entry;
use crate::{
    error::{AppError, Result},
    services::request::text,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::SqlitePool;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Correction {
    revision: i64,
    overrides: serde_json::Map<String, Value>,
}

pub async fn correct(
    db: &SqlitePool,
    owner: &str,
    id: &str,
    mut input: Correction,
) -> Result<Entry> {
    for (field, value) in &mut input.overrides {
        let valid = match (field.as_str(), value) {
            ("title" | "publisher", Value::String(s)) => {
                *s = text(s, field, 500).map_err(AppError::Validation)?;
                true
            }
            ("synopsis", Value::String(s)) => {
                s.chars().count() <= 10000
                    && !s.chars().any(|c| c.is_control() && !c.is_whitespace())
            }
            ("cover_url", Value::String(s)) => super::allowed_image(s, false),
            ("authors", Value::Array(names)) => {
                names.len() <= 40
                    && names.iter_mut().all(|name| {
                        if let Value::String(s) = name
                            && let Ok(trimmed) = text(s, "author", 300)
                        {
                            *s = trimmed;
                            true
                        } else {
                            false
                        }
                    })
            }
            _ => false,
        };
        if !valid {
            return Err(AppError::Validation(format!(
                "Invalid metadata field {field}"
            )));
        }
    }
    let entry = sqlx::query_as(
        "UPDATE reading_entries SET overrides=?, revision=revision+1
        WHERE owner_id=? AND id=? AND revision=? RETURNING *",
    )
    .bind(Value::Object(input.overrides))
    .bind(owner)
    .bind(id)
    .bind(input.revision)
    .fetch_optional(db)
    .await?;
    entry.ok_or_else(|| {
        AppError::Conflict("Entry changed or unavailable. Reload before editing.".into())
    })
}
