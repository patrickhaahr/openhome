mod apply;
pub(super) mod merge;
mod overrides;
mod refresh;
#[cfg(test)]
mod tests;

pub use apply::{Application, apply};
pub use overrides::{Correction, correct};
pub use refresh::start;

use super::providers::{Failure, Providers, catalog::Record};
use crate::{
    error::{AppError, Result},
    services::request::text,
};
use sqlx::SqlitePool;
use url::Url;

fn allowed_image(raw: &str, fixture: bool) -> bool {
    if fixture
        && let Some(id) = raw
            .strip_prefix("/reading-art/")
            .and_then(|s| s.strip_suffix(".svg"))
    {
        return !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    }
    raw.len() <= 2048
        && Url::parse(raw).is_ok_and(|url| {
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
                && matches!(
                    url.host_str(),
                    Some(
                        "s4.anilist.co"
                            | "assets.hardcover.app"
                            | "static.metron.cloud"
                            | "metron.cloud"
                    )
                )
        })
}

fn clean(mut record: Record, fixture: bool) -> Result<Record> {
    record.title = text(&record.title, "title", 500).map_err(AppError::Validation)?;
    record.cover_url = record.cover_url.filter(|s| allowed_image(s, fixture));
    record.banner_url = record.banner_url.filter(|s| allowed_image(s, fixture));
    record.synopsis = record
        .synopsis
        .map(|raw| {
            let doc = scraper::Html::parse_fragment(&raw);
            let mut words = String::new();
            for node in doc.root_element().descendants() {
                if let Some(value) = node.value().as_text()
                    && !node.ancestors().any(|ancestor| {
                        ancestor
                            .value()
                            .as_element()
                            .is_some_and(|e| matches!(e.name(), "script" | "style" | "template"))
                    })
                {
                    words.push_str(value);
                    words.push(' ');
                }
            }
            words
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(10000)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty());
    Ok(record)
}

pub struct Catalog<'a> {
    pub db: &'a SqlitePool,
    pub providers: &'a Providers,
    pub owner: &'a str,
    pub provider: &'a str,
}

impl Catalog<'_> {
    pub(super) async fn ready(&self) -> Result<()> {
        super::require_owner(self.db, self.owner).await?;
        if !matches!(self.provider, "metron" | "hardcover" | "anilist") {
            return Err(AppError::Validation("Unknown reading catalog".into()));
        }
        if sqlx::query(
            "SELECT 1 FROM reading_provider_limits WHERE provider=? AND retry_at>unixepoch()",
        )
        .bind(self.provider)
        .fetch_optional(self.db)
        .await?
        .is_some()
        {
            return Err(AppError::ServiceUnavailable(
                "Catalog rate limit reached. Try later.".into(),
            ));
        }
        Ok(())
    }

    pub(super) async fn response<T>(&self, result: std::result::Result<T, Failure>) -> Result<T> {
        let failure = match result {
            Ok(value) => return Ok(value),
            Err(error) => error,
        };
        if let Failure::Retry(delay) = failure {
            sqlx::query(
                "INSERT INTO reading_provider_limits(provider,retry_at) VALUES (?,unixepoch()+?)
              ON CONFLICT(provider) DO UPDATE SET retry_at=max(retry_at,excluded.retry_at)",
            )
            .bind(self.provider)
            .bind(i64::try_from(delay).unwrap_or(i64::MAX))
            .execute(self.db)
            .await?;
        }
        Err(AppError::ServiceUnavailable(
            match failure {
                Failure::Permission => "AniList tracker approval is required",
                Failure::Auth => "Configure an authorized token for this catalog",
                _ => "The catalog is unavailable or the result has changed. Search again later.",
            }
            .into(),
        ))
    }

    pub async fn search(&self, q: &str) -> Result<Vec<Record>> {
        let query = text(q, "query", 500).map_err(AppError::Validation)?;
        self.ready().await?;
        let results = self
            .response(
                self.providers
                    .for_services(self.db, self.owner, &[self.provider])
                    .await
                    .search(self.owner, self.provider, &query)
                    .await,
            )
            .await?;
        Ok(results
            .into_iter()
            .take(50)
            .filter_map(|record| clean(record, self.providers.fixture_base().is_some()).ok())
            .collect())
    }

    pub async fn detail(&self, id: &str, edition: Option<&str>) -> Result<Record> {
        let parse = |s: &str| {
            s.parse::<i64>()
                .ok()
                .filter(|n| *n > 0 && n.to_string() == s)
                .ok_or_else(|| AppError::Validation("Invalid catalog ID".into()))
        };
        let number = parse(id)?;
        let selection = edition.map(parse).transpose()?;
        if selection.is_some() && self.provider != "hardcover" {
            return Err(AppError::Validation(
                "Only Hardcover accepts an edition".into(),
            ));
        }
        self.ready().await?;
        let record = self
            .response(
                self.providers
                    .for_services(self.db, self.owner, &[self.provider])
                    .await
                    .detail(self.owner, self.provider, number, selection)
                    .await,
            )
            .await?;
        if record.external_id != id
            || record.provider != self.provider
            || edition.is_some() && record.edition_id.as_deref() != edition
        {
            return Err(AppError::Conflict("Catalog selection changed".into()));
        }
        clean(record, self.providers.fixture_base().is_some())
    }
}
