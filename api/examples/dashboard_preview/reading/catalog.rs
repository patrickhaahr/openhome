use axum::{
    Json,
    extract::{Path, Query},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub(super) struct Search {
    series_name: String,
    series_year_began: Option<i64>,
    number: Option<String>,
}

fn issues() -> impl Iterator<Item = Value> {
    [
        (40, "2015-01-14", "The team follows a signal beyond the edge of the city. At midnight, a second signal arrives from a world they thought they had lost."),
        (29, "2015-01-28", "A message arrives from beyond the breach as the team prepares a final rescue."),
        (41, "2015-02-11", "The city wakes to a strange new skyline. The team must discover what arrived with it."),
        (30, "2015-02-25", "An unlikely alliance forms as the last safe passage between two worlds begins to close."),
    ].into_iter().map(|(id, date, synopsis)| {
        let (series, title, year, volume, slug) = if id < 40 {
            (13, "New Avengers", 2013, 3, "new-avengers")
        } else {
            (12, "Avengers", 2012, 5, "avengers")
        };
        json!({
            "id":id, "series":{"id":series,"name":title,"year_began":year,"volume":volume,
                "genres":[{"name":"Superhero"},{"name":"Science fiction"}]},
            "number":id.to_string(),"store_date":date,
            "image":format!("/reading-art/{slug}-{id}.svg"),"publisher":{"name":"Marvel"},
            "desc":synopsis,"credits":[
                {"creator":"Alex Rivers","role":[{"name":"Writer"}]},
                {"creator":"Quinn Reed","role":[{"name":"Penciller"},{"name":"Inker"}]}
            ],"arcs":[{"name":"Time Runs Out"}],
            "characters":[{"name":"Captain America"},{"name":"Iron Man"},{"name":"Black Panther"}],
            "page_count":32,"attribution":[]
        })
    })
}

pub(super) async fn search(Query(query): Query<Search>) -> Json<Value> {
    let name = query.series_name.to_lowercase();
    let results: Vec<_> = issues()
        .filter(|row| {
            row["series"]["name"]
                .as_str()
                .is_some_and(|s| s.to_lowercase().contains(&name))
        })
        .filter(|row| {
            query
                .series_year_began
                .is_none_or(|year| row["series"]["year_began"] == year)
        })
        .filter(|row| query.number.as_ref().is_none_or(|n| row["number"] == *n))
        .map(|mut issue| {
            issue.as_object_mut().unwrap().retain(|key, _| {
                matches!(
                    key.as_str(),
                    "id" | "series" | "number" | "store_date" | "image"
                )
            });
            issue
        })
        .collect();
    Json(json!({"count":results.len(),"next":null,"previous":null,"results":results}))
}

pub(super) async fn detail(Path(id): Path<i64>) -> Result<Json<Value>, StatusCode> {
    issues()
        .find(|row| row["id"] == id)
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

pub(super) fn query(provider: &str, operation: &str, vars: &Value) -> Value {
    let q = vars["q"].as_str().unwrap_or_default().to_lowercase();
    if provider == "anilist" {
        let works: Vec<Value> = serde_json::from_str(include_str!("anilist.json")).unwrap();
        if operation.contains("CatalogSearch") {
            let hits = works
                .into_iter()
                .filter(|row| {
                    row["title"].as_object().is_some_and(|titles| {
                        titles.values().any(|name| {
                            name.as_str().is_some_and(|s| s.to_lowercase().contains(&q))
                        })
                    })
                })
                .map(|mut work| {
                    work.as_object_mut().unwrap().retain(|key, _| {
                        matches!(
                            key.as_str(),
                            "id" | "format"
                                | "title"
                                | "chapters"
                                | "volumes"
                                | "status"
                                | "startDate"
                                | "coverImage"
                                | "staff"
                        )
                    });
                    work
                })
                .collect::<Vec<_>>();
            return json!({"Page":{"media":hits}});
        }
        return json!({"Media":works.into_iter().find(|row| row["id"] == vars["id"])});
    }
    let mut book: Value = serde_json::from_str(include_str!("hardcover.json")).unwrap();
    if operation.contains("CatalogSearch") {
        let hit = [&book["title"], &book["contributions"][0]["author"]["name"]]
            .iter()
            .any(|value| {
                value
                    .as_str()
                    .is_some_and(|s| s.to_lowercase().contains(&q))
            });
        let ids = hit.then_some(&book["id"]).into_iter().collect::<Vec<_>>();
        return json!({"search":{"ids":ids,"error":null}});
    }
    let id = &vars["where"]["id"];
    if id.get("_eq").is_some_and(|v| v != &book["id"])
        || id["_in"]
            .as_array()
            .is_some_and(|ids| !ids.contains(&book["id"]))
    {
        return json!({"books":[]});
    }
    let filter = &vars["edition"];
    let editions = book["editions"].as_array_mut().unwrap();
    editions.retain(|edition| {
        filter["id"].get("_eq").is_none_or(|v| edition["id"] == *v)
            && filter["_or"].as_array().is_none_or(|conditions| {
                conditions.iter().any(|condition| {
                    ["isbn_10", "isbn_13"]
                        .iter()
                        .any(|key| condition[key]["_eq"] == edition[key])
                })
            })
    });
    if editions.is_empty() {
        return json!({"books":[]});
    }
    json!({"books":[book]})
}
