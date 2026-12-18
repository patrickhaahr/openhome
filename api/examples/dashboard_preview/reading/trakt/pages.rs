use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Library, title};

#[derive(Deserialize)]
pub(super) struct Pagination {
    page: usize,
    limit: usize,
    extended: Option<String>,
}

impl Pagination {
    pub(super) fn values(self, items: Vec<Value>, progress: bool) -> Response {
        let cap = if progress { 100 } else { 250 };
        if self.page == 0
            || self.limit == 0
            || self.limit > cap
            || (progress && self.extended.as_deref() != Some("progress"))
        {
            return StatusCode::BAD_REQUEST.into_response();
        }
        let count = items.len();
        let data = items
            .into_iter()
            .skip((self.page - 1).saturating_mul(self.limit))
            .take(self.limit)
            .collect::<Vec<_>>();
        (
            [
                ("x-pagination-page", self.page.to_string()),
                (
                    "x-pagination-page-count",
                    count.div_ceil(self.limit).to_string(),
                ),
                ("x-pagination-item-count", count.to_string()),
                ("x-pagination-limit", self.limit.to_string()),
            ],
            Json(data),
        )
            .into_response()
    }
}

#[derive(Deserialize)]
pub(super) struct Search {
    r#type: String,
}

pub(super) async fn search(Path(id): Path<i64>, Query(search): Query<Search>) -> Json<Value> {
    let kind = search.r#type;
    Json(json!([{"type":kind, (kind):title(id)}]))
}

pub(super) async fn show(Path(id): Path<i64>) -> Json<Value> {
    Json(title(id))
}

pub(super) async fn history(
    State(library): State<Library>,
    Path((kind, id)): Path<(String, i64)>,
    Query(page): Query<Pagination>,
) -> Response {
    let account = library.lock().await;
    let items = if kind == "movies" {
        if account.watched.contains(&id) {
            vec![json!({"movie":title(id)})]
        } else {
            vec![]
        }
    } else {
        account
            .episodes
            .iter()
            .filter(|(show, _, _)| *show == id)
            .map(|(_, season, episode)| {
                json!({
                    "show":title(id),"episode":{"season":season,"number":episode}
                })
            })
            .collect()
    };
    page.values(items, false)
}
