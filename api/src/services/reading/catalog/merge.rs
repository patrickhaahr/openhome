use crate::services::reading::chapters;
use sqlx::SqliteConnection;
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct Adoption {
    external_id: String,
    #[sqlx(json)]
    local: BTreeSet<i32>,
    #[sqlx(json)]
    imported: BTreeSet<i32>,
}

pub(in crate::services::reading) async fn adopt_import(
    db: &mut SqliteConnection,
    owner: &str,
    id: &str,
    import: &str,
    provider: &str,
    work: &str,
    edition: Option<&str>,
) -> sqlx::Result<bool> {
    let adoption: Option<Adoption> = sqlx::query_as(
        "SELECT e.external_id, local.chapters AS local, e.chapters AS imported FROM reading_entries e
         JOIN reading_sync_points p ON p.entry_id=e.id
         JOIN reading_connections c ON c.owner_id=e.owner_id AND c.provider=e.source
         JOIN reading_entries local ON local.owner_id=e.owner_id AND local.id=?1
         WHERE e.owner_id=?2 AND e.id=?3 AND e.source=?4 AND e.external_id=c.account||':'||?5
         AND (e.catalog_edition_id IS NULL OR e.catalog_edition_id=?6)
         AND e.request_id IS NULL AND e.goodreads_id IS NULL AND e.catalog_applied=0
         AND e.overrides='{}' AND e.status=p.status AND e.progress=p.progress
         AND p.conflict_id IS NULL AND p.sending_status IS NULL
         AND (local.source IS NULL OR local.source='goodreads')",
    )
    .bind(id)
    .bind(owner)
    .bind(import)
    .bind(provider)
    .bind(work)
    .bind(edition)
    .fetch_optional(&mut *db)
    .await?;
    let Some(mut adoption) = adoption else {
        return Ok(false);
    };
    if !adoption.imported.is_subset(&adoption.local) {
        adoption.local.extend(adoption.imported);
        chapters::save(db, owner, id, &adoption.local).await?;
    }
    sqlx::query(
        "UPDATE OR IGNORE reading_list_entries SET entry_id=? WHERE owner_id=? AND entry_id=?",
    )
    .bind(id)
    .bind(owner)
    .bind(import)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "UPDATE reading_sync_points SET entry_id=?1, conflict_id=?2,
        conflict_revision=(SELECT revision+1 FROM reading_entries WHERE id=?1),
        conflict_status=status, conflict_progress=progress,
        conflict_total=(SELECT total FROM reading_entries WHERE id=?3),
        conflict_edition_id=(SELECT catalog_edition_id FROM reading_entries WHERE id=?3)
        WHERE entry_id=?3",
    )
    .bind(id)
    .bind(Uuid::new_v4().to_string())
    .bind(import)
    .execute(&mut *db)
    .await?;
    sqlx::query("DELETE FROM reading_entries WHERE id=? AND owner_id=?")
        .bind(import)
        .bind(owner)
        .execute(&mut *db)
        .await?;
    sqlx::query("UPDATE reading_entries SET source=?,external_id=? WHERE owner_id=? AND id=?")
        .bind(provider)
        .bind(adoption.external_id)
        .bind(owner)
        .bind(id)
        .execute(db)
        .await?;
    Ok(true)
}
