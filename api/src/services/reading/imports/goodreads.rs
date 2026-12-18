use crate::{
    error::{AppError, Result},
    services::{reading::providers::catalog::Record, request::text},
};
use csv::{ReaderBuilder, Trim};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use uuid::Uuid;

#[derive(Deserialize)]
struct Book {
    #[serde(rename = "Book Id")]
    id: u64,
    #[serde(rename = "Title")]
    title: String,
    #[serde(rename = "Exclusive Shelf")]
    shelf: String,
    #[serde(rename = "Number of Pages", default)]
    pages: Option<u32>,
    #[serde(rename = "Author", default)]
    author: String,
    #[serde(rename = "Additional Authors", default)]
    contributors: String,
    #[serde(rename = "Publisher", default)]
    publisher: String,
    #[serde(rename = "Binding", default)]
    binding: String,
    #[serde(rename = "Year Published", default)]
    year: String,
    #[serde(rename = "Original Publication Year", default)]
    original_year: String,
    #[serde(rename = "Average Rating", default)]
    rating: String,
    #[serde(rename = "ISBN", default)]
    isbn: String,
    #[serde(rename = "ISBN13", default)]
    isbn13: String,
}

fn isbn(raw: &str) -> Option<String> {
    let value = raw
        .trim_start_matches('=')
        .trim_matches('"')
        .replace(['-', ' '], "")
        .to_ascii_uppercase();
    let divisor = match value.len() {
        10 => 11,
        13 if value.starts_with("978") || value.starts_with("979") => 10,
        _ => return None,
    };
    let mut sum: u32 = 0;
    for (index, ch) in value.chars().enumerate() {
        let digit = if ch == 'X' && index == 9 && value.len() == 10 {
            10
        } else {
            ch.to_digit(10)?
        };
        let weight = if value.len() == 10 {
            10 - index as u32
        } else if index.is_multiple_of(2) {
            1
        } else {
            3
        };
        sum += weight * digit;
    }
    sum.is_multiple_of(divisor).then_some(value)
}

impl Book {
    fn metadata(&self) -> Record {
        let authors = std::iter::once(self.author.as_str())
            .chain(self.contributors.split(','))
            .filter_map(|author| text(author, "author", 500).ok())
            .take(50)
            .collect();
        let release_date = [&self.year, &self.original_year]
            .into_iter()
            .find(|year| {
                year.len() == 4 && year.bytes().all(|c| c.is_ascii_digit()) && *year != "0000"
            })
            .cloned();
        Record {
            provider: "goodreads".into(),
            external_id: self.id.to_string(),
            title: self.title.clone(),
            format: "book".into(),
            unit: "page".into(),
            pages: self.pages.filter(|&n| n > 0).map(i64::from),
            authors,
            publisher: text(&self.publisher, "publisher", 500).ok(),
            edition: text(&self.binding, "binding", 100).ok(),
            release_date,
            isbn: isbn(&self.isbn13).or_else(|| isbn(&self.isbn)),
            score: self.rating.parse().ok().filter(|n| (0.0..=5.0).contains(n)),
            ..Record::default()
        }
    }
}

fn invalid_export() -> AppError {
    AppError::Validation(
        "Use a Goodreads library CSV with Book Id, Title and Exclusive Shelf columns".into(),
    )
}

pub async fn goodreads(db: &SqlitePool, owner: &str, csv: &str) -> Result<Value> {
    if csv.len() > 8 * 1024 * 1024 {
        return Err(AppError::Validation(
            "Upload up to 8 MiB of Goodreads CSV at a time".into(),
        ));
    }
    let mut reader = ReaderBuilder::new()
        .trim(Trim::All)
        .from_reader(csv.as_bytes());
    let headers = reader.headers().map_err(|_| invalid_export())?;
    for name in ["Book Id", "Title", "Exclusive Shelf"] {
        if !headers.iter().any(|header| header == name) {
            return Err(invalid_export());
        }
    }

    let mut books = Vec::new();
    for row in reader.deserialize::<Book>() {
        if books.len() == 10_000 {
            return Err(AppError::Validation(
                "Import at most 10,000 books at a time".into(),
            ));
        }
        let book = row.map_err(|_| invalid_export())?;
        if book.id == 0 || text(&book.title, "title", 500).is_err() {
            return Err(invalid_export());
        }
        books.push(book);
    }
    let mut tx = db.begin().await?;
    let mut added = 0;
    let mut skipped = 0;
    for book in books {
        let total = book.pages.filter(|pages| *pages > 0);
        let (status, progress) = match book.shelf.as_str() {
            "to-read" => ("planning", 0),
            "currently-reading" => ("reading", 0),
            "read" => ("complete", total.unwrap_or_default()),
            _ => {
                skipped += 1;
                continue;
            }
        };
        let id = Uuid::new_v4().to_string();
        let saved: String = sqlx::query_scalar(
            "INSERT INTO reading_entries
             (id, owner_id, title, format, unit, status, progress, total, source, external_id,
              goodreads_id, goodreads_metadata)
             VALUES (?1, ?2, ?3, 'book', 'page', ?4, ?5, ?6, 'goodreads', ?7, ?7, ?8)
             ON CONFLICT(owner_id, goodreads_id) DO UPDATE SET
               goodreads_metadata = json_patch(COALESCE(goodreads_metadata, '{}'), excluded.goodreads_metadata),
               refresh_at = CASE WHEN catalog_work_id IS NULL
                 AND excluded.goodreads_metadata ->> 'isbn' IS NOT NULL
                 AND excluded.goodreads_metadata ->> 'isbn' IS NOT goodreads_metadata ->> 'isbn'
                 THEN 0 ELSE refresh_at END
             RETURNING id",
        )
        .bind(&id)
        .bind(owner)
        .bind(&book.title)
        .bind(status)
        .bind(progress)
        .bind(total)
        .bind(book.id.to_string())
        .bind(sqlx::types::Json(book.metadata()))
        .fetch_one(&mut *tx)
        .await?;
        if saved == id {
            added += 1;
        } else {
            skipped += 1;
        }
    }
    tx.commit().await?;
    Ok(json!({ "added": added, "skipped": skipped }))
}

#[cfg(test)]
mod tests;
