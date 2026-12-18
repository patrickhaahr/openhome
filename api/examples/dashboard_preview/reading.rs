use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use openhome_api::services::reading::{providers::Providers, sync};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::Mutex;

use super::stubs::serve;

mod catalog;
mod oauth;
mod trakt;

type Accounts = Arc<Mutex<HashMap<String, Value>>>;

pub async fn start(db: SqlitePool) -> anyhow::Result<Providers> {
    let base = serve(
        Router::new()
            .route("/metron", get(catalog::search))
            .route("/metron/", get(catalog::search))
            .route("/metron/{id}/", get(catalog::detail))
            .route("/{provider}", post(graphql))
            .route_layer(axum::middleware::from_fn(check_token))
            .route("/fixture/{owner}", get(view).put(change))
            .with_state(Accounts::default())
            .merge(oauth::router())
            .merge(trakt::router()),
    )
    .await?;
    println!("Reading fixture: {base}");
    let providers = Providers::fixture(&base);
    openhome_api::services::reading::catalog::start(db.clone(), providers.clone());
    sync::start(db, providers.clone());
    Ok(providers)
}

async fn check_token(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<axum::response::Response, StatusCode> {
    if request.headers().get("authorization").is_none_or(|value| {
        !value.as_bytes().starts_with(b"Bearer ") || value.as_bytes().starts_with(b"Bearer invalid")
    }) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(request).await)
}

async fn view(State(accounts): State<Accounts>, Path(owner): Path<String>) -> Json<Value> {
    Json(
        accounts
            .lock()
            .await
            .get(&owner)
            .cloned()
            .unwrap_or_default(),
    )
}

async fn change(
    State(accounts): State<Accounts>,
    Path(owner): Path<String>,
    Json(values): Json<HashMap<String, Value>>,
) {
    if let Some(account) = accounts.lock().await.get_mut(&owner) {
        for (key, value) in values {
            account[key] = value;
        }
    }
}

async fn graphql(
    State(accounts): State<Accounts>,
    Path(provider): Path<String>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> Json<Value> {
    let query = request["query"].as_str().unwrap_or_default();
    let vars = &request["variables"];
    if query.contains("CatalogSearch") || query.contains("CatalogDetail") {
        return Json(json!({"data":catalog::query(&provider, query, vars)}));
    }
    let owner = headers["authorization"]
        .to_str()
        .unwrap_or_default()
        .trim_start_matches("Bearer ");
    let mut accounts = accounts.lock().await;
    let id = accounts.len() + 1;
    let account = accounts.entry(owner.into()).or_insert_with(|| {
        json!({
            "id":id,"pages":25,"book":2,"chapter":4,"manga":"CURRENT","writes":0
        })
    });
    if query.contains("mutation") {
        account["writes"] = json!(account["writes"].as_u64().unwrap_or_default() + 1);
    }
    let data = if provider == "anilist" {
        anilist(account, query, vars)
    } else {
        hardcover(account, query, vars)
    };
    Json(json!({"data":data}))
}

fn anilist(account: &mut Value, query: &str, vars: &Value) -> Value {
    if query.contains("SaveMediaListEntry") {
        if vars["id"] == 92 || vars["mediaId"] == 102 {
            account["volumes"] = vars["progressVolumes"].clone();
            account["novel"] = vars["status"].clone();
        } else {
            account["chapter"] = vars["progress"].clone();
            account["manga"] = vars["status"].clone();
        }
        return json!({"SaveMediaListEntry":vars});
    }
    let mut list = vec![json!({
        "id":91,"mediaId":101,"userId":account["id"],"status":account["manga"],
        "progress":account["chapter"],"progressVolumes":0,
        "media":{"format":"MANGA","chapters":12,"volumes":2,"title":{"userPreferred":"Moonlight Express"}}
    })];
    if !account["novel"].is_null() {
        list.push(json!({
            "id":92,"mediaId":102,"userId":account["id"],"status":account["novel"],
            "progress":0,"progressVolumes":account["volumes"],
            "media":{"format":"NOVEL","chapters":null,"volumes":4,"title":{"userPreferred":"Moonlight Express"}}
        }));
    }
    if !vars["mediaId"].is_null() {
        list.retain(|row| row["mediaId"] == vars["mediaId"]);
    }
    json!({"Viewer":{"id":account["id"]},"Page":{"pageInfo":{"hasNextPage":false},"mediaList":list}})
}

fn hardcover(account: &mut Value, query: &str, vars: &Value) -> Value {
    if query.contains("AddReading") {
        account["edition"] = vars["edition"].clone();
    }
    let (edition, pages) = if account["edition"] == 552 {
        (552, 352)
    } else {
        (551, 320)
    };
    if query.contains("HardcoverProgress") {
        account["pages"] = vars["pages"].clone();
    }
    if query.contains("HardcoverStatus") || query.contains("AddReading") {
        account["book"] = vars["status"].clone();
        account["pages"] = if account["book"] == 3 {
            json!(pages)
        } else {
            json!(0)
        };
    }
    let read = json!({"id":66,"progress_pages":account["pages"],"edition":{"id":edition,"pages":pages},
        "finished_at":(account["book"]==3).then_some("2026-01-02")});
    let book = json!({"id":11,"book_id":55,"status_id":account["book"],"edition_id":edition,
        "book":{"title":"The Glass Harbour","pages":320},"edition":{"id":edition,"pages":pages},"user_book_reads":[read]});
    let mut books = vec![];
    if !account["book"].is_null() && vars.get("book").is_none_or(|id| id == 55) {
        books.push(&book);
    }
    json!({"me":[{"id":account["id"],"user_books":books}],
        "insert_user_book":{"error":null,"user_book":book},
        "update_user_book":{"error":null,"user_book":book},
        "update_user_book_read":{"error":null,"user_book_read":read}})
}
