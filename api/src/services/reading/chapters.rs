use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool, types::Json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    revision: i64,
    chapter: i32,
    completed: bool,
}

#[derive(sqlx::FromRow, Serialize)]
struct Chapters {
    owner_id: String,
    entry_id: String,
    revision: i64,
    total: Option<i64>,
    #[sqlx(json)]
    completed: BTreeSet<i32>,
}

#[derive(Serialize)]
pub struct Snapshot {
    #[serde(flatten)]
    chapters: Chapters,
    completed_count: usize,
    next_chapter: Option<i32>,
}

impl Chapters {
    fn snapshot(self) -> Snapshot {
        let next_chapter = (1..=i32::MAX)
            .find(|n| !self.completed.contains(n))
            .filter(|&n| self.total.is_none_or(|total| i64::from(n) <= total));
        Snapshot {
            completed_count: self.completed.len(),
            next_chapter,
            chapters: self,
        }
    }

    fn set(&mut self, mark: &Mark) -> Result<bool> {
        if mark.chapter < 1 || mark.revision < 0 {
            return Err(AppError::Validation("Invalid chapter or revision".into()));
        }
        if self.completed.contains(&mark.chapter) == mark.completed {
            return Ok(false);
        }
        if self.revision != mark.revision {
            return Err(AppError::Conflict(
                "Chapters changed. Reload before editing.".into(),
            ));
        }
        if mark.completed {
            if self
                .total
                .is_some_and(|total| i64::from(mark.chapter) > total)
            {
                return Err(AppError::Validation("Chapter exceeds the total".into()));
            }
            self.completed.insert(mark.chapter);
        } else {
            self.completed.remove(&mark.chapter);
        }
        self.revision += 1;
        Ok(true)
    }
}

async fn load(db: &mut SqliteConnection, owner: &str, id: &str) -> Result<Chapters> {
    sqlx::query_as(
        "SELECT owner_id, id AS entry_id, chapter_revision AS revision,
         CASE WHEN unit='chapter' THEN total END AS total, chapters AS completed
         FROM reading_entries WHERE owner_id=? AND id=? AND (format<>'comic' OR unit='chapter')",
    )
    .bind(owner)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::NotFound("No chapter checklist for this reading entry".into()))
}

pub async fn read(db: &SqlitePool, owner: &str, id: &str) -> Result<Snapshot> {
    let mut conn = db.acquire().await?;
    Ok(load(&mut conn, owner, id).await?.snapshot())
}

pub async fn set(db: &SqlitePool, owner: &str, id: &str, mark: Mark) -> Result<Snapshot> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let mut chapters = load(&mut tx, owner, id).await?;
    if chapters.set(&mark)? {
        save(&mut tx, owner, id, &chapters.completed).await?;
    }
    tx.commit().await?;
    Ok(chapters.snapshot())
}

pub(super) async fn save(
    db: &mut SqliteConnection,
    owner: &str,
    id: &str,
    completed: &BTreeSet<i32>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE reading_entries SET chapters=?, chapter_revision=chapter_revision+1
         WHERE owner_id=? AND id=?",
    )
    .bind(Json(completed))
    .bind(owner)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}
