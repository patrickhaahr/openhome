use crate::{
    error::{AppError, Result},
    services::request::{Patch, parse_request_id, text},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Entry {
    pub id: String,
    pub owner_id: String,
    pub title: String,
    pub format: String,
    pub unit: String,
    pub year: Option<i64>,
    pub issue: Option<String>,
    pub status: String,
    pub progress: i64,
    pub total: Option<i64>,
    pub source: Option<String>,
    pub external_id: Option<String>,
    pub revision: i64,
    #[sqlx(rename = "display_metadata")]
    pub metadata: Option<serde_json::Value>,
    pub overrides: serde_json::Value,
    pub catalog_applied: bool,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    #[default]
    Planning,
    Reading,
    Complete,
}

impl Status {
    pub(super) fn validate(&self, progress: i64, total: Option<i64>) -> Result<&'static str> {
        if progress < 0 || total.is_some_and(|n| n <= 0 || progress > n) {
            return Err(AppError::Validation(
                "Progress must be non-negative and cannot exceed a positive total".into(),
            ));
        }
        match self {
            Self::Planning if progress != 0 => {
                Err(AppError::Validation("A planned work starts at zero".into()))
            }
            Self::Planning => Ok("planning"),
            Self::Reading => Ok("reading"),
            Self::Complete => Ok("complete"),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AddEntry {
    request_id: String,
    title: String,
    format: String,
    unit: String,
    year: Option<i64>,
    issue: Option<String>,
    #[serde(default)]
    status: Status,
    #[serde(default)]
    progress: i64,
    total: Option<i64>,
    list_id: Option<String>,
}

impl AddEntry {
    fn normalize(&mut self) -> Result<()> {
        self.title = text(&self.title, "title", 500).map_err(AppError::Validation)?;
        self.request_id = parse_request_id(&self.request_id).map_err(AppError::Validation)?;
        match self.format.as_str() {
            "comic" => {
                if !matches!(self.year, Some(1..=9999)) {
                    return Err(AppError::Validation("Enter the comic series year".into()));
                }
                self.issue = Some(
                    text(self.issue.as_deref().unwrap_or_default(), "issue", 80)
                        .map_err(AppError::Validation)?,
                );
            }
            "book" | "novel" | "light_novel" | "manga" => {
                if self.issue.is_some() || self.year.is_some() || self.unit == "issue" {
                    return Err(AppError::Validation(
                        "Only comics have issues and series years".into(),
                    ));
                }
            }
            _ => return Err(AppError::Validation("Unknown reading format".into())),
        }
        if !matches!(self.unit.as_str(), "volume" | "chapter" | "page" | "issue") {
            return Err(AppError::Validation("Unknown unit of progress".into()));
        }
        Ok(())
    }
}

pub async fn add_entry(db: &SqlitePool, owner: &str, mut input: AddEntry) -> Result<(Entry, bool)> {
    input.normalize()?;
    let status = input.status.validate(input.progress, input.total)?;
    super::require_owner(db, owner).await?;
    let details = serde_json::to_string(&input).map_err(anyhow::Error::from)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if let Some(entry) = sqlx::query_as(
        "SELECT * FROM reading_entries WHERE request_id = ? AND owner_id = ? AND request_details = ?",
    )
    .bind(&input.request_id)
    .bind(owner)
    .bind(&details)
    .fetch_optional(&mut *tx)
    .await?
    {
        tx.commit().await?;
        return Ok((entry, true));
    }
    let entry: Entry = sqlx::query_as(
        "INSERT INTO reading_entries
         (id, owner_id, title, format, unit, year, issue, status, progress, total, request_id, request_details)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING *",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(owner)
    .bind(input.title)
    .bind(input.format)
    .bind(input.unit)
    .bind(input.year)
    .bind(input.issue)
    .bind(status)
    .bind(input.progress)
    .bind(input.total)
    .bind(input.request_id)
    .bind(details)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(ref cause) if cause.is_unique_violation() => {
            AppError::Conflict("This comic issue or request_id is already in use".into())
        }
        other => other.into(),
    })?;
    if let Some(list_id) = input.list_id {
        append(&mut tx, owner, &list_id, &entry.id).await?;
    }
    tx.commit().await?;
    Ok((entry, false))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditEntry {
    revision: i64,
    status: Status,
    progress: i64,
    #[serde(default)]
    total: Patch<i64>,
}

pub async fn edit_entry(db: &SqlitePool, owner: &str, id: &str, edit: EditEntry) -> Result<Entry> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let before: Entry =
        sqlx::query_as("SELECT * FROM reading_entries WHERE owner_id = ? AND id = ?")
            .bind(owner)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::NotFound("Reading entry not found".into()))?;
    if before.revision != edit.revision {
        return Err(AppError::Conflict(
            "Progress changed. Reload before editing.".into(),
        ));
    }
    let total = match edit.total {
        Patch::Missing => before.total,
        Patch::Value(value) => value,
    };
    let status = edit.status.validate(edit.progress, total)?;
    let source = if before.catalog_applied {
        before
            .metadata
            .as_ref()
            .and_then(|m| m["provider"].as_str())
    } else {
        before.source.as_deref()
    };
    if matches!(source, Some("anilist" | "hardcover")) && total != before.total {
        return Err(AppError::Validation(
            "The connected service provides the total".into(),
        ));
    }
    let progress = normalized_progress(source, status, edit.progress, total)?;
    let entry = sqlx::query_as(
        "UPDATE reading_entries SET status = ?, progress = ?, total = ?, revision = revision + 1
         WHERE owner_id = ? AND id = ? RETURNING *",
    )
    .bind(status)
    .bind(progress)
    .bind(total)
    .bind(owner)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(entry)
}

pub(super) fn normalized_progress(
    source: Option<&str>,
    status: &str,
    progress: i64,
    total: Option<i64>,
) -> Result<i64> {
    let progress = match (source, status, total) {
        (Some("hardcover"), "reading", Some(n)) if progress == n => {
            return Err(AppError::Validation(
                "Mark the book complete to record the final page".into(),
            ));
        }
        (Some("hardcover"), "complete", Some(n)) => n,
        _ => progress,
    };

    Ok(progress)
}

pub(super) async fn append(
    db: &mut sqlx::SqliteConnection,
    owner: &str,
    list_id: &str,
    id: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO reading_list_entries (owner_id, list_id, entry_id, position)
             SELECT ?, ?, ?, COALESCE(MAX(position) + 1, 0)
             FROM reading_list_entries WHERE list_id = ? ON CONFLICT(list_id,entry_id) DO NOTHING",
    )
    .bind(owner)
    .bind(list_id)
    .bind(id)
    .bind(list_id)
    .execute(db)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(ref cause) if cause.is_foreign_key_violation() => {
            AppError::NotFound("Reading list not found".into())
        }
        other => other.into(),
    })?;

    Ok(())
}
