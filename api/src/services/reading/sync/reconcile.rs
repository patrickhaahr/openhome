use std::collections::HashMap;

use sqlx::{SqliteConnection, SqlitePool};
use uuid::Uuid;

use super::super::providers::{Library, Remote, Target};
use super::worker::Job;

#[derive(sqlx::FromRow)]
struct Local {
    id: String,
    external_id: String,
    revision: i64,
    status: String,
    progress: i64,
    total: Option<i64>,
    unit: String,
    edition: Option<String>,
    baseline: String,
    count: i64,
    sending_status: Option<String>,
    sending_progress: Option<i64>,
    conflict_id: Option<String>,
}

pub(super) struct Push {
    pub id: String,
    pub revision: i64,
    pub status: String,
    pub progress: i64,
    pub target: Target,
}

enum Action {
    Unchanged,
    Apply,
    Send,
    Conflict,
}

impl Local {
    fn compare(&self, remote: &Remote) -> Action {
        let local = (self.status.as_str(), self.progress);
        let incoming = (remote.status.as_str(), remote.progress);
        let baseline = (self.baseline.as_str(), self.count);
        let sending = self.sending_status.as_deref().zip(self.sending_progress);
        if self.unit != remote.unit
            || self.edition.as_ref().is_some_and(|id| {
                remote.context["edition_id"]
                    .as_i64()
                    .is_none_or(|n| n.to_string() != *id)
            })
        {
            return Action::Conflict;
        }
        if local == incoming {
            return if baseline == incoming
                && self.total == remote.total
                && sending.is_none()
                && self.conflict_id.is_none()
            {
                Action::Unchanged
            } else {
                Action::Apply
            };
        }
        if self.conflict_id.is_some() {
            return Action::Conflict;
        }
        if incoming == baseline || Some(incoming) == sending {
            if remote.total.is_some_and(|n| {
                self.progress > n
                    || (remote.unit == "page" && self.status == "reading" && self.progress == n)
            }) {
                return Action::Conflict;
            }
            return Action::Send;
        }
        if local == baseline && sending.is_none() {
            return Action::Apply;
        }
        Action::Conflict
    }
}

pub(super) async fn apply(
    db: &mut SqliteConnection,
    id: &str,
    status: &str,
    progress: i64,
    total: Option<i64>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE reading_entries SET status = ?1, progress = ?2, total = ?3, revision = revision + 1
        WHERE id = ?4 AND (status <> ?1 OR progress <> ?2 OR total IS NOT ?3)",
    )
    .bind(status)
    .bind(progress)
    .bind(total)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn acknowledge(
    db: &mut SqliteConnection,
    id: &str,
    status: &str,
    progress: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT OR REPLACE INTO reading_sync_points(entry_id, status, progress) VALUES (?, ?, ?)",
    )
    .bind(id)
    .bind(status)
    .bind(progress)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn conflict(
    db: &mut SqliteConnection,
    id: &str,
    revision: i64,
    remote: &Remote,
    generation: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE reading_sync_points SET conflict_revision = ?1, conflict_status = ?2,
          conflict_progress = ?3, conflict_total = ?4, conflict_id = ?5, conflict_edition_id = ?7
         WHERE entry_id = ?6
         AND EXISTS (SELECT 1 FROM reading_connections WHERE generation=?8)
         AND (conflict_revision IS NOT ?1 OR conflict_status IS NOT ?2
          OR conflict_progress IS NOT ?3 OR conflict_total IS NOT ?4 OR conflict_edition_id IS NOT ?7)",
    )
    .bind(revision)
    .bind(&remote.status)
    .bind(remote.progress)
    .bind(remote.total)
    .bind(Uuid::new_v4().to_string())
    .bind(id)
    .bind(remote.context["edition_id"].as_i64().map(|n| n.to_string()))
    .bind(generation)
    .execute(db)
    .await?;
    Ok(())
}

async fn bind_goodreads(
    db: &mut SqliteConnection,
    owner: &str,
    account: &str,
    books: &[Remote],
) -> sqlx::Result<()> {
    let mut by_isbn = HashMap::new();
    for book in books {
        let Some(edition) = book.context["edition_id"].as_i64().filter(|n| *n > 0) else {
            continue;
        };
        for name in ["isbn_10", "isbn_13"] {
            if let Some(isbn) = book.context[name].as_str() {
                by_isbn
                    .entry(isbn.replace(['-', ' '], "").to_ascii_uppercase())
                    .and_modify(|candidate| *candidate = None)
                    .or_insert(Some((&book.media_id, edition)));
            }
        }
    }
    if by_isbn.is_empty() {
        return Ok(());
    }
    let copies: Vec<(String, String)> = sqlx::query_as(
        "SELECT id,goodreads_metadata ->> 'isbn' FROM reading_entries
         WHERE owner_id=? AND source='goodreads' AND goodreads_metadata ->> 'isbn' IS NOT NULL",
    )
    .bind(owner)
    .fetch_all(&mut *db)
    .await?;
    let mut by_work = HashMap::new();
    for (id, isbn) in copies {
        if let Some(&Some((work, edition))) = by_isbn.get(&isbn) {
            by_work
                .entry(work)
                .and_modify(|candidate| *candidate = None)
                .or_insert(Some((id, edition)));
        }
    }
    for (work, candidate) in by_work {
        let Some((id, edition)) = candidate else {
            continue;
        };
        let updated = sqlx::query(
            "UPDATE OR IGNORE reading_entries SET source='hardcover', external_id=?1 || ':' || ?2,
              catalog_source='hardcover', catalog_work_id=?2, catalog_edition_id=?3, refresh_at=0
             WHERE id=?4 AND unit='page' AND (catalog_source IS NULL OR catalog_source='hardcover')
               AND (catalog_work_id IS NULL OR catalog_work_id=?2)
               AND (catalog_edition_id IS NULL OR catalog_edition_id=?3)",
        )
        .bind(account)
        .bind(work)
        .bind(edition.to_string())
        .bind(&id)
        .execute(&mut *db)
        .await?;
        if updated.rows_affected() == 1 {
            acknowledge(db, &id, "pending", 0).await?;
            continue;
        }
        let edition = edition.to_string();
        let import: Option<String> = sqlx::query_scalar(
            "SELECT e.id FROM reading_entries e JOIN reading_entries g ON g.owner_id=e.owner_id
             WHERE g.id=?1 AND g.unit='page' AND (g.catalog_source IS NULL OR g.catalog_source='hardcover')
             AND (g.catalog_work_id IS NULL OR g.catalog_work_id=?2)
             AND (g.catalog_edition_id IS NULL OR g.catalog_edition_id=?3)
             AND e.source='hardcover' AND e.external_id=?4||':'||?2")
            .bind(&id).bind(work).bind(&edition).bind(account).fetch_optional(&mut *db).await?;
        if let Some(import) = import
            && super::super::catalog::merge::adopt_import(
                db,
                owner,
                &id,
                &import,
                "hardcover",
                work,
                Some(&edition),
            )
            .await?
        {
            sqlx::query(
                "UPDATE reading_entries SET catalog_source='hardcover', catalog_work_id=?,
               catalog_edition_id=?, refresh_at=0, revision=revision+1 WHERE id=?",
            )
            .bind(work)
            .bind(edition)
            .bind(id)
            .execute(&mut *db)
            .await?;
        }
    }
    Ok(())
}

pub(super) async fn merge(
    db: &SqlitePool,
    job: &Job,
    library: Library,
) -> sqlx::Result<Option<Vec<Push>>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let account = library.account;
    let bound = sqlx::query(
        "UPDATE OR IGNORE reading_connections SET account = ?1
         WHERE generation = ?2 AND (account IS NULL OR account = ?1)",
    )
    .bind(&account)
    .bind(&job.generation)
    .execute(&mut *tx)
    .await?;
    if bound.rows_affected() == 0 {
        return Ok(None);
    }
    let bound: Vec<String> = sqlx::query_scalar(
        "UPDATE OR IGNORE reading_entries
         SET source = catalog_source, external_id = ? || ':' || catalog_work_id
         WHERE owner_id = ? AND catalog_source = ? AND catalog_applied = 1
           AND (source IS NULL OR source = 'goodreads') AND catalog_work_id IS NOT NULL
         RETURNING id",
    )
    .bind(&account)
    .bind(&job.owner_id)
    .bind(&job.provider)
    .fetch_all(&mut *tx)
    .await?;
    for id in bound {
        acknowledge(&mut tx, &id, "pending", 0).await?;
    }
    if job.provider == "hardcover" {
        bind_goodreads(&mut tx, &job.owner_id, &account, &library.entries).await?;
    }
    let entries: Vec<Local> = sqlx::query_as(
        "SELECT e.id, e.external_id, e.status, e.progress, e.total, e.unit, e.revision, e.catalog_edition_id AS edition,
             p.status AS baseline, p.progress AS count, p.sending_status, p.sending_progress, p.conflict_id
         FROM reading_entries e JOIN reading_sync_points p ON p.entry_id = e.id
         WHERE e.owner_id = ? AND e.source = ? AND e.external_id LIKE ? || ':%'",
    )
    .bind(&job.owner_id)
    .bind(&job.provider)
    .bind(&account)
    .fetch_all(&mut *tx)
    .await?;
    let mut entries: HashMap<_, _> = entries
        .into_iter()
        .map(|entry| (entry.external_id.clone(), entry))
        .collect();
    let mut pushes = Vec::new();
    for remote in library.entries {
        let external_id = format!("{account}:{}", remote.media_id);
        let Some(local) = entries.remove(&external_id) else {
            let id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO reading_entries
                 (id, owner_id, title, format, unit, status, progress, total, source, external_id,
                  catalog_source, catalog_work_id, catalog_edition_id)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&id)
            .bind(&job.owner_id)
            .bind(remote.title)
            .bind(remote.format)
            .bind(remote.unit)
            .bind(&remote.status)
            .bind(remote.progress)
            .bind(remote.total)
            .bind(&job.provider)
            .bind(external_id)
            .bind(&job.provider)
            .bind(&remote.media_id)
            .bind(remote.context["edition_id"].as_i64().map(|n| n.to_string()))
            .execute(&mut *tx)
            .await?;
            acknowledge(&mut tx, &id, &remote.status, remote.progress).await?;
            continue;
        };
        if local.edition.is_none()
            && let Some(edition) = remote.context["edition_id"].as_i64()
        {
            sqlx::query(
                "UPDATE reading_entries SET catalog_edition_id = ?, refresh_at = 0 WHERE id = ?",
            )
            .bind(edition.to_string())
            .bind(&local.id)
            .execute(&mut *tx)
            .await?;
        }
        match local.compare(&remote) {
            Action::Unchanged => (),
            Action::Apply => {
                apply(
                    &mut tx,
                    &local.id,
                    &remote.status,
                    remote.progress,
                    remote.total,
                )
                .await?;
                acknowledge(&mut tx, &local.id, &remote.status, remote.progress).await?;
            }
            Action::Send => pushes.push(Push {
                id: local.id,
                revision: local.revision,
                status: local.status,
                progress: local.progress,
                target: Target::Update(remote),
            }),
            Action::Conflict => {
                conflict(&mut tx, &local.id, local.revision, &remote, &job.generation).await?;
            }
        }
    }
    for local in entries.into_values() {
        if local.baseline != "pending" || local.conflict_id.is_some() {
            continue;
        }
        let Some(media_id) = local
            .external_id
            .split_once(':')
            .and_then(|(_, id)| id.parse::<i32>().ok())
            .filter(|n| *n > 0)
        else {
            continue;
        };
        let edition = match local.edition {
            Some(id) => match id.parse::<i32>() {
                Ok(n) if n > 0 => Some(i64::from(n)),
                _ => continue,
            },
            None => None,
        };
        let progress = if job.provider == "hardcover" && local.status == "reading" {
            0
        } else {
            local.progress
        };
        pushes.push(Push {
            id: local.id,
            revision: local.revision,
            status: local.status,
            progress,
            target: Target::Create {
                media_id: i64::from(media_id),
                edition,
                unit: local.unit,
            },
        });
    }
    tx.commit().await?;
    Ok(Some(pushes))
}
