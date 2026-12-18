use reqwest::Client;
use serde_json::{Value, json};

use super::super::{Failure, graphql};
use super::Record;

#[cfg(test)]
mod tests;

const SEARCH: &str = "
query CatalogSearch($q: String!) {
  search(query: $q, per_page: 8) { ids error }
}";

const DETAIL: &str = "
query CatalogDetail($where: books_bool_exp!, $edition: editions_bool_exp!, $limit: Int!) {
  books(where: $where, limit: 8) {
    id title pages description release_date rating image { url }
    contributions(where: {contributor_role: {slug: {_eq: \"author\"}}}, limit: 12) {
      author { name }
    }
    taggable_counts(where: {tag: {tag_category: {slug: {_in: [\"genre\", \"genres\"]}}}},
                    order_by: {count: desc}, limit: 12) { tag { tag } }
    featured_book_series { position series { name } }
    editions(where: $edition, order_by: [{users_count: desc}, {id: asc}], limit: $limit) {
      id title edition_format language { language } publisher { name }
      pages release_date isbn_13 isbn_10 image { url }
    }
  }
}";

fn text(value: &Value) -> Option<String> {
    Some(value.as_str()?.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn rows(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn record(book: &Value, edition: &Value) -> Option<Record> {
    let series = &book["featured_book_series"];
    let label = [
        text(&edition["edition_format"]),
        text(&edition["language"]["language"]),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let pages = if edition.is_null() {
        &book["pages"]
    } else {
        &edition["pages"]
    };
    Some(Record {
        provider: "hardcover".into(),
        external_id: book["id"].as_i64().filter(|n| *n > 0)?.to_string(),
        title: text(&edition["title"]).or_else(|| text(&book["title"]))?,
        format: "book".into(),
        unit: "page".into(),
        edition_id: if edition.is_null() {
            None
        } else {
            Some(edition["id"].as_i64().filter(|n| *n > 0)?.to_string())
        },
        edition: (!label.is_empty()).then_some(label),
        isbn: text(&edition["isbn_13"]).or_else(|| text(&edition["isbn_10"])),
        publisher: text(&edition["publisher"]["name"]),
        pages: pages.as_i64().filter(|n| *n > 0),
        release_date: text(&edition["release_date"]).or_else(|| text(&book["release_date"])),
        cover_url: text(&edition["image"]["url"]).or_else(|| text(&book["image"]["url"])),
        synopsis: text(&book["description"]),
        score: number(&book["rating"]).filter(|n| (0.0..=5.0).contains(n)),
        authors: rows(&book["contributions"])
            .filter_map(|row| text(&row["author"]["name"]))
            .collect(),
        genres: rows(&book["taggable_counts"])
            .filter_map(|row| text(&row["tag"]["tag"]))
            .collect(),
        series: text(&series["series"]["name"]),
        series_order: number(&series["position"]).map(|n| n.to_string()),
        ..Record::default()
    })
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.parse().ok())
        .filter(|n| n.is_finite())
}

fn isbn(query: &str) -> Option<String> {
    let value = query.replace(['-', ' '], "").to_ascii_uppercase();
    match value.as_bytes() {
        [digits @ .., last]
            if (digits.len() == 9 && (*last == b'X' || last.is_ascii_digit())
                || digits.len() == 12 && last.is_ascii_digit())
                && digits.iter().all(u8::is_ascii_digit) =>
        {
            Some(value)
        }
        _ => None,
    }
}

pub(super) async fn search(
    client: &Client,
    url: &str,
    token: &str,
    q: &str,
) -> Result<Vec<Record>, Failure> {
    let code = isbn(q);
    let mut ids = Vec::new();
    let variables = if let Some(value) = &code {
        let filter = json!({"_or":[{"isbn_10":{"_eq":value}},{"isbn_13":{"_eq":value}}]});
        json!({"where":{"editions":filter},"edition":filter,"limit":4})
    } else {
        let data = graphql(client, url, token, SEARCH, json!({"q":q})).await?;
        let results = &data["search"];
        if !results["error"].is_null() {
            return Err(Failure::Invalid);
        }
        ids = results["ids"]
            .as_array()
            .ok_or(Failure::Invalid)?
            .iter()
            .filter_map(Value::as_i64)
            .filter(|n| *n > 0)
            .take(8)
            .collect();
        if ids.is_empty() {
            return Ok(vec![]);
        }
        json!({"where":{"id":{"_in":ids}},"edition":{},"limit":4})
    };
    let mut data = graphql(client, url, token, DETAIL, variables).await?;
    let books = data["books"].as_array_mut().ok_or(Failure::Invalid)?;
    books.sort_by_key(|book| ids.iter().position(|id| book["id"] == *id));
    let mut results = Vec::new();
    for book in books {
        if code.is_none() && !book["id"].as_i64().is_some_and(|id| ids.contains(&id)) {
            continue;
        }
        let editions = book["editions"].as_array().ok_or(Failure::Invalid)?;
        if editions.is_empty() && code.is_none() {
            results.extend(record(book, &Value::Null));
        }
        for edition in editions {
            if !edition.is_null()
                && code.as_ref().is_none_or(|value| {
                    edition["isbn_10"] == value.as_str() || edition["isbn_13"] == value.as_str()
                })
            {
                results.extend(record(book, edition));
            }
        }
    }
    Ok(results)
}

pub(super) async fn detail(
    client: &Client,
    url: &str,
    token: &str,
    id: i64,
    edition: Option<i64>,
) -> Result<Record, Failure> {
    let valid_id = 1..=i64::from(i32::MAX);
    if !valid_id.contains(&id) || edition.is_some_and(|id| !valid_id.contains(&id)) {
        return Err(Failure::Invalid);
    }
    let filter = edition.map_or_else(|| json!({}), |id| json!({"id":{"_eq":id}}));
    let variables = json!({"where":{"id":{"_eq":id}},"edition":filter,"limit":1});
    let data = graphql(client, url, token, DETAIL, variables).await?;
    let book = rows(&data["books"])
        .find(|book| book["id"] == id)
        .ok_or(Failure::Invalid)?;
    let selected = match edition {
        Some(number) => rows(&book["editions"])
            .find(|entry| entry["id"] == number)
            .ok_or(Failure::Invalid)?,
        None => &Value::Null,
    };
    record(book, selected).ok_or(Failure::Invalid)
}
