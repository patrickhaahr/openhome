use super::super::providers::Providers;
use super::{Catalog, Record};
use crate::error::Result;
use sqlx::SqlitePool;
use std::time::Duration;

#[derive(sqlx::FromRow)]
struct Job {
    id: String,
    owner_id: String,
    title: String,
    format: String,
    year: Option<i64>,
    issue: Option<String>,
    isbn: Option<String>,
    catalog_source: Option<String>,
    catalog_work_id: Option<String>,
    catalog_edition_id: Option<String>,
    refresh_at: i64,
}

impl Job {
    async fn lookup(&self, db: &SqlitePool, providers: &Providers) -> Result<Option<Record>> {
        let suggested = match self.format.as_str() {
            "comic" => "metron",
            "manga" | "light_novel" => "anilist",
            _ => "hardcover",
        };
        let provider = self.catalog_source.as_deref().unwrap_or(suggested);
        let catalog = Catalog {
            db,
            providers,
            owner: &self.owner_id,
            provider,
        };
        if let Some(id) = &self.catalog_work_id {
            return catalog
                .detail(id, self.catalog_edition_id.as_deref())
                .await
                .map(Some);
        }
        let query = match (&self.issue, self.year) {
            (Some(issue), Some(year)) => format!("{} ({year}) #{issue}", self.title),
            _ => self.isbn.as_ref().unwrap_or(&self.title).clone(),
        };
        let mut candidates = catalog.search(&query).await?.into_iter().filter(|r| {
            (r.format == self.format || self.format == "novel" && r.format == "book")
                && r.year == self.year
                && r.issue == self.issue
                && (self.isbn.is_some() || r.title.to_lowercase() == self.title.to_lowercase())
        });
        let Some(mut work) = candidates.next() else {
            return Ok(None);
        };
        for other in candidates {
            if other.external_id != work.external_id || self.isbn.is_some() {
                return Ok(None);
            }
            work.edition_id = None;
        }
        let detail = catalog
            .detail(&work.external_id, work.edition_id.as_deref())
            .await?;
        Ok(
            (detail.title == work.title && detail.issue == work.issue && detail.year == work.year)
                .then_some(detail),
        )
    }
}

pub(super) async fn refresh(db: &SqlitePool, providers: &Providers) -> Result<()> {
    let Some(job) = sqlx::query_as::<_, Job>(
        "SELECT *,json_extract(goodreads_metadata,'$.isbn') AS isbn
        FROM reading_entries WHERE refresh_at<=unixepoch()
        ORDER BY refresh_at, rowid LIMIT 1",
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(());
    };
    let result = job.lookup(db, providers).await;
    let delay = match &result {
        Ok(Some(_)) => 604800,
        Ok(None) => 86400,
        Err(_) => 3600,
    };
    let work = result.ok().flatten();
    let total = work.as_ref().and_then(Record::total);
    sqlx::query(
        "UPDATE reading_entries SET refresh_at=unixepoch()+?1,
            catalog_source=coalesce(?2,catalog_source),catalog_work_id=coalesce(?3,catalog_work_id),
            catalog_edition_id=coalesce(?4,catalog_edition_id),metadata=coalesce(?5,metadata),
            total=CASE WHEN catalog_applied=1 AND status<>'complete' AND (source IS NULL OR source='goodreads')
                AND ?6>=progress AND unit=?7 AND NOT (unit='page' AND status='reading' AND ?6=progress)
                THEN ?6 ELSE total END,
            revision=revision+CASE WHEN catalog_applied=1 AND status<>'complete' AND (source IS NULL OR source='goodreads')
                AND ?6>=progress AND unit=?7 AND total IS NOT ?6 AND NOT (unit='page' AND status='reading' AND ?6=progress)
                THEN 1 ELSE 0 END
         WHERE id=?8 AND refresh_at=?9 AND catalog_source IS ?10 AND catalog_work_id IS ?11 AND catalog_edition_id IS ?12"
    )
    .bind(delay)
    .bind(work.as_ref().map(|w|&w.provider))
    .bind(work.as_ref().map(|w|&w.external_id))
    .bind(work.as_ref().and_then(|w|w.edition_id.as_ref()))
    .bind(work.as_ref().map(sqlx::types::Json))
    .bind(total)
    .bind(work.as_ref().map(|w|&w.unit))
    .bind(job.id)
    .bind(job.refresh_at)
    .bind(job.catalog_source)
    .bind(job.catalog_work_id)
    .bind(job.catalog_edition_id)
    .execute(db).await?;
    Ok(())
}

pub fn start(db: SqlitePool, providers: Providers) {
    tokio::spawn(async move {
        let delay = if providers.fixture_base().is_some() {
            Duration::from_millis(300)
        } else {
            Duration::from_secs(5)
        };
        while !db.is_closed() {
            if refresh(&db, &providers).await.is_err() {
                tracing::warn!("Reading metadata refresh unavailable");
            }
            tokio::time::sleep(delay).await;
        }
    });
}
