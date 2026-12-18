use super::super::{
    Entry,
    entries::{Status, append, normalized_progress},
    providers::Providers,
    reused_request,
};
use super::{Catalog, Record};
use crate::{
    error::{AppError, Result},
    services::request::parse_request_id,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Application {
    request_id: String,
    provider: String,
    external_id: String,
    edition_id: Option<String>,
    entry_id: Option<String>,
    revision: Option<i64>,
    status: Option<Status>,
    progress: Option<i64>,
    list_id: Option<String>,
}

async fn replay(
    db: &mut SqliteConnection,
    owner: &str,
    key: &str,
    payload: &str,
) -> Result<Option<Entry>> {
    let Some((id, old)) = sqlx::query_as::<_, (String, String)>(
        "SELECT entry_id,payload FROM reading_applications WHERE owner_id=? AND request_id=?",
    )
    .bind(owner)
    .bind(key)
    .fetch_optional(&mut *db)
    .await?
    else {
        return Ok(None);
    };
    if old != payload {
        return Err(reused_request());
    }
    Ok(Some(
        sqlx::query_as("SELECT * FROM reading_entries WHERE owner_id=? AND id=?")
            .bind(owner)
            .bind(id)
            .fetch_one(db)
            .await?,
    ))
}

fn collision() -> AppError {
    AppError::Conflict(
        "This work already has a library entry. Select it and check the current revision.".into(),
    )
}

async fn existing(
    db: &mut SqliteConnection,
    owner: &str,
    input: &Application,
    work: &Record,
) -> Result<Option<Entry>> {
    let matches: Vec<Entry> = sqlx::query_as(
        "SELECT * FROM reading_entries WHERE owner_id=? AND (
         (catalog_source=? AND catalog_work_id=?) OR
         (format='comic' AND title=? COLLATE NOCASE AND year=? AND issue=? COLLATE NOCASE) OR
         (?='hardcover' AND json_extract(goodreads_metadata,'$.isbn')=?))",
    )
    .bind(owner)
    .bind(&work.provider)
    .bind(&work.external_id)
    .bind(&work.title)
    .bind(work.year)
    .bind(&work.issue)
    .bind(&work.provider)
    .bind(&work.isbn)
    .fetch_all(&mut *db)
    .await?;
    let row = if let Some(id) = &input.entry_id {
        let mut others = matches.iter().filter(|e| e.id != *id);
        if let Some(import) = others.next() {
            if others.next().is_some() {
                return Err(collision());
            }
            if !super::merge::adopt_import(
                db,
                owner,
                id,
                &import.id,
                &work.provider,
                &work.external_id,
                work.edition_id.as_deref(),
            )
            .await?
            {
                return Err(collision());
            }
        }
        let row: Entry = sqlx::query_as("SELECT * FROM reading_entries WHERE owner_id=? AND id=?")
            .bind(owner)
            .bind(id)
            .fetch_optional(&mut *db)
            .await?
            .ok_or_else(|| AppError::NotFound("Reading entry not found".into()))?;
        if Some(row.revision) != input.revision {
            return Err(collision());
        }
        row
    } else if matches.len() > 1 {
        return Err(collision());
    } else if let Some(row) = matches.into_iter().next() {
        row
    } else {
        return Ok(None);
    };
    if row.unit != work.unit
        || (row.format != work.format && !(row.format == "novel" && work.format == "book"))
        || (row.format == "comic" && (row.year != work.year || row.issue != work.issue))
        || (matches!(row.source.as_deref(), Some("anilist" | "hardcover"))
            && (row.source.as_deref() != Some(work.provider.as_str())
                || row
                    .external_id
                    .as_deref()
                    .and_then(|v| v.split_once(':'))
                    .map(|(_, id)| id)
                    != Some(work.external_id.as_str())))
    {
        return Err(AppError::Conflict(
            "The selected work does not match this entry's identity or progress unit".into(),
        ));
    }
    if work.provider == "hardcover"
        && work.edition_id.is_none()
        && sqlx::query(
            "SELECT 1 FROM reading_entries WHERE id=? AND catalog_edition_id IS NOT NULL",
        )
        .bind(&row.id)
        .fetch_optional(db)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict(
            "Choose an edition before replacing these details".into(),
        ));
    }
    Ok(Some(row))
}

impl Record {
    pub(super) fn total(&self) -> Option<i64> {
        match self.unit.as_str() {
            "issue" => Some(1),
            "chapter" => self.chapters,
            "volume" => self.volumes,
            _ => self.pages,
        }
    }
}

pub async fn apply(
    db: &SqlitePool,
    providers: &Providers,
    owner: &str,
    mut input: Application,
) -> Result<(Entry, bool)> {
    input.request_id = parse_request_id(&input.request_id).map_err(AppError::Validation)?;
    if input.revision.is_some() != input.entry_id.is_some() {
        return Err(AppError::Validation(
            "Provide both entry_id and revision for an existing entry".into(),
        ));
    }
    let payload = serde_json::to_string(&input).map_err(anyhow::Error::from)?;
    let key = &input.request_id;
    {
        let mut connection = db.acquire().await?;
        if let Some(entry) = replay(&mut connection, owner, key, &payload).await? {
            return Ok((entry, true));
        }
    }
    let catalog = Catalog {
        db,
        providers,
        owner,
        provider: &input.provider,
    };
    let work = catalog
        .detail(&input.external_id, input.edition_id.as_deref())
        .await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if let Some(entry) = replay(&mut tx, owner, key, &payload).await? {
        return Ok((entry, true));
    }
    let old = existing(&mut tx, owner, &input, &work).await?;
    let prior = old.as_ref();
    let progress = input
        .progress
        .unwrap_or_else(|| prior.map_or(0, |e| e.progress));
    let total = work.total().or_else(|| prior.and_then(|e| e.total));
    let status = input
        .status
        .unwrap_or_else(|| match prior.map(|e| e.status.as_str()) {
            Some("complete") => Status::Complete,
            Some("reading") => Status::Reading,
            _ if progress > 0 => Status::Reading,
            _ => Status::Planning,
        });
    let progress = if matches!(status, Status::Complete) && input.progress.is_none() {
        total.unwrap_or(progress)
    } else {
        progress
    };
    let status = status.validate(progress, total)?;
    let progress = normalized_progress(Some(&work.provider), status, progress, total)?;
    if let Some(entry) = prior
        && input.entry_id.is_none()
        && (entry.status != status
            || entry.progress != progress
            || entry
                .metadata
                .as_ref()
                .and_then(|m| m["edition_id"].as_str())
                != work.edition_id.as_deref()
                && entry
                    .metadata
                    .as_ref()
                    .is_some_and(|m| m["provider"] == work.provider))
    {
        return Err(collision());
    }
    let id = prior.map_or_else(|| Uuid::new_v4().to_string(), |e| e.id.clone());
    if old.is_none() {
        sqlx::query("INSERT INTO reading_entries(id,owner_id,title,format,unit,year,issue,revision) VALUES(?,?,?,?,?,?,?,0)")
            .bind(&id).bind(owner).bind(&work.title).bind(&work.format).bind(&work.unit).bind(work.year).bind(&work.issue)
            .execute(&mut *tx).await?;
    }
    let entry=sqlx::query_as("UPDATE reading_entries SET catalog_source=?, catalog_work_id=?, catalog_edition_id=?,
        catalog_applied=1,metadata=?,refresh_at=unixepoch()+604800,status=?,progress=?,total=?,revision=revision+1
        WHERE owner_id=? AND id=? RETURNING *")
        .bind(&work.provider).bind(&work.external_id).bind(&work.edition_id).bind(sqlx::types::Json(&work))
        .bind(status).bind(progress).bind(total).bind(owner).bind(&id).fetch_one(&mut *tx).await?;
    if let Some(list) = input.list_id {
        append(&mut tx, owner, &list, &id).await?;
    }
    sqlx::query(
        "INSERT INTO reading_applications(owner_id,request_id,entry_id,payload) VALUES(?,?,?,?)",
    )
    .bind(owner)
    .bind(key)
    .bind(id)
    .bind(payload)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((entry, false))
}
