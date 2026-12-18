use std::collections::HashSet;

use serde::Deserialize;

use super::{Entry, Library};
use crate::{
    error::{AppError, Result},
    services::request::text,
};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    q: Option<String>,
    entry_id: Option<String>,
    status: Option<String>,
    #[serde(default)]
    next_up: bool,
}

fn matches(entry: &Entry, query: &str) -> bool {
    let contains = |s: &str| s.to_lowercase().contains(query);
    if contains(&entry.title) {
        return true;
    }
    entry.metadata.as_ref().is_some_and(|metadata| {
        ["title", "series", "isbn"]
            .iter()
            .any(|key| metadata[key].as_str().is_some_and(contains))
            || metadata["authors"].as_array().is_some_and(|authors| {
                authors
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .any(contains)
            })
    })
}

pub fn filter(mut library: Library, filter: Filter) -> Result<Library> {
    let query = filter
        .q
        .map(|q| text(&q, "q", 500).map(|s| s.to_lowercase()))
        .transpose()
        .map_err(AppError::Validation)?;
    if !matches!(
        filter.status.as_deref(),
        None | Some("planning" | "reading" | "complete")
    ) {
        return Err(AppError::Validation("Invalid reading status".into()));
    }
    let next = filter.next_up.then(|| {
        library
            .lists
            .iter()
            .filter_map(|list| list.next_id.as_ref())
            .collect::<HashSet<_>>()
    });
    library.entries.retain(|entry| {
        filter.entry_id.as_ref().is_none_or(|id| id == &entry.id)
            && filter.status.as_ref().is_none_or(|s| s == &entry.status)
            && next.as_ref().is_none_or(|ids| ids.contains(&entry.id))
            && query.as_deref().is_none_or(|q| matches(entry, q))
    });
    Ok(library)
}
