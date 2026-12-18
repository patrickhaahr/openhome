use crate::{
    error::{AppError, Result},
    services::request::{parse_request_id, text},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool, types::Json};
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct List {
    id: String,
    owner_id: String,
    name: String,
    entry_ids: Json<Vec<String>>,
    pub(super) next_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddList {
    request_id: String,
    name: String,
}

pub(super) async fn load(
    db: &mut SqliteConnection,
    owner: &str,
    id: Option<&str>,
) -> Result<Vec<List>> {
    Ok(sqlx::query_as(
        "SELECT l.id, l.owner_id, l.name,
            (SELECT json_group_array(entry_id ORDER BY position)
             FROM reading_list_entries WHERE list_id = l.id) AS entry_ids,
            (SELECT m.entry_id FROM reading_list_entries m
             JOIN reading_entries e ON e.id = m.entry_id
             WHERE m.list_id = l.id AND e.status != 'complete'
             ORDER BY m.position LIMIT 1) AS next_id
         FROM reading_lists l WHERE l.owner_id = ? AND (? IS NULL OR l.id = ?)
         ORDER BY l.rowid DESC",
    )
    .bind(owner)
    .bind(id)
    .bind(id)
    .fetch_all(db)
    .await?)
}

async fn list(db: &mut SqliteConnection, owner: &str, id: &str) -> Result<List> {
    load(db, owner, Some(id))
        .await?
        .pop()
        .ok_or_else(|| AppError::NotFound("Reading list not found".into()))
}

pub async fn add_list(db: &SqlitePool, owner: &str, request: AddList) -> Result<(List, bool)> {
    let name = text(&request.name, "name", 500).map_err(AppError::Validation)?;
    let key = parse_request_id(&request.request_id).map_err(AppError::Validation)?;
    super::require_owner(db, owner).await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row = sqlx::query(
        "INSERT INTO reading_lists (id, owner_id, name, request_id)
         VALUES (?, ?, ?, ?) ON CONFLICT(request_id) DO NOTHING",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(owner)
    .bind(&name)
    .bind(&key)
    .execute(&mut *tx)
    .await?;
    let id: String = sqlx::query_scalar(
        "SELECT id FROM reading_lists WHERE request_id = ? AND owner_id = ? AND name = ?",
    )
    .bind(key)
    .bind(owner)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(super::reused_request)?;
    let result = list(&mut tx, owner, &id).await?;
    tx.commit().await?;
    Ok((result, row.rows_affected() == 0))
}

pub async fn replace_order(
    db: &SqlitePool,
    owner: &str,
    id: &str,
    expected: &[String],
    entries: Vec<String>,
) -> Result<List> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if list(&mut tx, owner, id).await?.entry_ids.0 != expected {
        return Err(AppError::Conflict(
            "Reading order changed. Refresh before editing.".into(),
        ));
    }
    sqlx::query("DELETE FROM reading_list_entries WHERE owner_id = ? AND list_id = ?")
        .bind(owner)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO reading_list_entries (owner_id, list_id, entry_id, position)
         SELECT ?, ?, value, key FROM json_each(?)",
    )
    .bind(owner)
    .bind(id)
    .bind(Json(entries))
    .execute(&mut *tx)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(ref cause) if cause.is_unique_violation() => {
            AppError::Validation("A reading list cannot repeat an entry".into())
        }
        sqlx::Error::Database(ref cause) if cause.is_foreign_key_violation() => {
            AppError::NotFound("Reading list or entry not found for this household member".into())
        }
        other => other.into(),
    })?;
    let result = list(&mut tx, owner, id).await?;
    tx.commit().await?;
    Ok(result)
}
