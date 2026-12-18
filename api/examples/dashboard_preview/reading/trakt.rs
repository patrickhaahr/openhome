mod pages;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::media::catalogue;

type Library = Arc<Mutex<Account>>;
const DATE: &str = "2026-01-03T00:00:00.000Z";

#[derive(Default, Serialize)]
struct Account {
    movies: BTreeSet<i64>,
    shows: BTreeSet<i64>,
    watched: BTreeSet<i64>,
    episodes: BTreeSet<(i64, i64, i64)>,
    writes: usize,
}

#[derive(Deserialize)]
struct Change {
    movies: Option<BTreeSet<i64>>,
    shows: Option<BTreeSet<i64>>,
    watched: Option<BTreeSet<i64>>,
    episodes: Option<BTreeSet<(i64, i64, i64)>>,
}

pub(super) fn router() -> Router {
    Router::new()
        .route("/trakt/users/settings", get(settings))
        .route("/trakt/search/tmdb/{id}", get(pages::search))
        .route("/trakt/sync/history/{kind}/{id}", get(pages::history))
        .route("/trakt/shows/{id}", get(pages::show))
        .route("/trakt/sync/watchlist/{kind}", get(plans))
        .route("/trakt/sync/watched/{kind}", get(watched))
        .route("/trakt/shows/{id}/progress/watched", get(progress))
        .route("/trakt/sync/watchlist", post(add_plan))
        .route("/trakt/sync/watchlist/remove", post(remove_plan))
        .route("/trakt/sync/history", post(history))
        .route_layer(axum::middleware::from_fn(authorize))
        .route("/fixture/trakt/account", get(view).put(change))
        .with_state(Library::default())
}

async fn authorize(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<axum::response::Response, StatusCode> {
    for (name, expected) in [
        ("authorization", "Bearer fixture-trakt"),
        ("trakt-api-key", "fixture-client"),
        ("trakt-api-version", "2"),
    ] {
        if request
            .headers()
            .get(name)
            .is_none_or(|value| value != expected)
        {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }
    Ok(next.run(request).await)
}

async fn settings() -> Json<Value> {
    Json(json!({"user":{"ids":{"uuid":"c1f251f4-3c11-44a7-a44b-09d1d4feef42"}}}))
}

async fn view(State(library): State<Library>) -> Json<Value> {
    Json(json!(&*library.lock().await))
}

async fn change(State(library): State<Library>, Json(change): Json<Change>) {
    let mut account = library.lock().await;
    if let Some(value) = change.movies {
        account.movies = value;
    }
    if let Some(value) = change.shows {
        account.shows = value;
    }
    if let Some(value) = change.watched {
        account.watched = value;
    }
    if let Some(value) = change.episodes {
        account.episodes = value;
    }
}

fn title(id: i64) -> Value {
    let name = catalogue()
        .into_iter()
        .find(|row| row.id == id)
        .map_or_else(|| format!("Preview title {id}"), |row| row.title);
    let mut value = json!({"title":name,"ids":{"tmdb":id,"trakt":id}});
    if id == 94605 {
        value["status"] = json!("ended");
        value["aired_episodes"] = json!(18);
    } else {
        value["status"] = json!("returning series");
        value["aired_episodes"] = json!(30);
    }
    value
}

async fn plans(
    State(library): State<Library>,
    Path(kind): Path<String>,
    Query(page): Query<pages::Pagination>,
) -> Response {
    let account = library.lock().await;
    let (keys, media) = if kind == "movies" {
        (&account.movies, "movie")
    } else {
        (&account.shows, "show")
    };
    page.values(
        keys.iter()
            .map(|&id| json!({"type":media,(media):title(id),"listed_at":DATE}))
            .collect(),
        false,
    )
}

async fn watched(
    State(library): State<Library>,
    Path(kind): Path<String>,
    Query(page): Query<pages::Pagination>,
) -> Response {
    let account = library.lock().await;
    if kind == "movies" {
        return page.values(
            account
                .watched
                .iter()
                .map(|&id| json!({"movie":title(id),"plays":1,"last_watched_at":DATE}))
                .collect(),
            false,
        );
    }
    let mut shows: BTreeMap<i64, BTreeMap<i64, Vec<Value>>> = BTreeMap::new();
    for &(id, season, episode) in &account.episodes {
        shows
            .entry(id)
            .or_default()
            .entry(season)
            .or_default()
            .push(json!({"number":episode,"plays":1,"last_watched_at":DATE}));
    }
    page.values(
        shows
            .into_iter()
            .map(|(id, records)| {
                let seasons = records
                    .into_iter()
                    .map(|(number, episodes)| json!({"number":number,"episodes":episodes}))
                    .collect::<Vec<_>>();
                let mut show = title(id);
                show["status"] = Value::Null;
                json!({"show":show,"last_watched_at":DATE,"seasons":seasons})
            })
            .collect(),
        true,
    )
}

async fn progress(
    State(library): State<Library>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, StatusCode> {
    if id != 94605 {
        return Err(StatusCode::NOT_FOUND);
    }
    let account = library.lock().await;
    let mut total = 0;
    let seasons = (1..=2)
        .map(|season| {
            let episodes = (1..=9)
                .map(|number| {
                    let completed = account.episodes.contains(&(id, season, number));
                    total += i64::from(completed);
                    json!({"number":number,"completed":completed})
                })
                .collect::<Vec<_>>();
            json!({"number":season,"episodes":episodes})
        })
        .collect::<Vec<_>>();
    Ok(Json(
        json!({"aired":18,"completed":total,"seasons":seasons}),
    ))
}

async fn add_plan(
    State(library): State<Library>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    plan(&mut *library.lock().await, &body, true)
}

async fn remove_plan(
    State(library): State<Library>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    plan(&mut *library.lock().await, &body, false)
}

fn plan(account: &mut Account, body: &Value, add: bool) -> Result<Json<Value>, StatusCode> {
    let (entries, key) = if body["movies"][0].is_object() {
        (&mut account.movies, "movies")
    } else {
        (&mut account.shows, "shows")
    };
    let id = body[key][0]["ids"]["tmdb"]
        .as_i64()
        .ok_or(StatusCode::BAD_REQUEST)?;
    let changed = if add {
        entries.insert(id)
    } else {
        entries.remove(&id)
    };
    account.writes += 1;
    let verb = if add { "added" } else { "deleted" };
    Ok(Json(
        json!({(verb):{(key):usize::from(changed)},"existing":{(key):usize::from(!changed)},"not_found":{"movies":[],"shows":[]}}),
    ))
}

async fn history(
    State(library): State<Library>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let mut account = library.lock().await;
    let key = if let Some(id) = body["movies"][0]["ids"]["tmdb"].as_i64() {
        account.movies.remove(&id);
        account.watched.insert(id);
        "movies"
    } else {
        let show = &body["shows"][0];
        let id = show["ids"]["tmdb"]
            .as_i64()
            .ok_or(StatusCode::BAD_REQUEST)?;
        let season = &show["seasons"][0];
        let number = season["number"].as_i64().ok_or(StatusCode::BAD_REQUEST)?;
        let episode = season["episodes"][0]["number"]
            .as_i64()
            .ok_or(StatusCode::BAD_REQUEST)?;
        account.shows.remove(&id);
        account.episodes.insert((id, number, episode));
        "episodes"
    };
    account.writes += 1;
    Ok(Json(
        json!({"added":{(key):1},"not_found":{"movies":[],"shows":[],"episodes":[]}}),
    ))
}
