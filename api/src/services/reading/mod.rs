pub mod catalog;
pub mod chapters;
pub mod imports;
pub mod providers;
pub mod query;
pub mod sync;

mod entries;
mod lists;

pub use entries::{AddEntry, EditEntry, Entry, add_entry, edit_entry};
pub use lists::{AddList, List, add_list, replace_order};

use crate::error::{AppError, Result};
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Serialize)]
pub struct Library {
    entries: Vec<Entry>,
    lists: Vec<List>,
}

pub async fn require_owner(db: &SqlitePool, owner: &str) -> Result<()> {
    sqlx::query("SELECT 1 FROM household_users WHERE id = ?")
        .bind(owner)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::NotFound("Household User not found".into()))?;
    Ok(())
}

pub async fn library(db: &SqlitePool, owner: &str) -> Result<Library> {
    require_owner(db, owner).await?;
    let mut tx = db.begin().await?;
    let entries =
        sqlx::query_as("SELECT * FROM reading_entries WHERE owner_id = ? ORDER BY rowid DESC")
            .bind(owner)
            .fetch_all(&mut *tx)
            .await?;
    let lists = lists::load(&mut tx, owner, None).await?;
    tx.commit().await?;
    Ok(Library { entries, lists })
}

fn reused_request() -> AppError {
    AppError::Conflict("This request_id was used for a different addition".into())
}
