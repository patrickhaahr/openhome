mod chapters;

use crate::common::{
    owner_id, request, send_request, test_app, test_app_with_db, test_app_with_pool,
};
use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};

async fn library_path(app: &Router, name: &str) -> String {
    format!("/api/household-users/{}/reading", owner_id(app, name).await)
}

async fn create(app: &Router, path: &str, body: Value) -> Value {
    let (status, added) = request(app, Method::POST, path, body).await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["replayed"], false);
    added
}

async fn library(app: &Router, base: &str) -> Value {
    let (status, body) = request(app, Method::GET, base, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn comic(key: &str, series: &str, year: i64, issue: &str) -> Value {
    json!({"request_id":key,"title":series,"format":"comic","year":year,"issue":issue,"unit":"issue"})
}

#[tokio::test]
async fn mixed_series_resume_in_planned_order_and_corrections_do_not_touch_another_owner() {
    let (app, state) = test_app_with_db().await;
    let alex = library_path(&app, "Alex").await;
    let robin = library_path(&app, "Robin").await;
    let lists = format!("{alex}/lists");
    let entries = format!("{alex}/entries");
    let input = json!({"name":"Road to Secret Wars","request_id":"event"});
    let created = create(&app, &lists, input.clone()).await;
    let list_id = &created["list"]["id"];
    let mut first = comic("first", "Avengers", 2012, "40");
    first["list_id"] = list_id.clone();
    let mut second = comic("second", "New Avengers", 2013, "29");
    second["list_id"] = list_id.clone();
    let one = create(&app, &entries, first.clone()).await;
    let two = create(&app, &entries, second).await;
    let issue = one["entry"]["id"].as_str().unwrap();
    let next = &two["entry"]["id"];
    let other = create(
        &app,
        &format!("{robin}/entries"),
        comic("other", "Avengers", 2012, "40"),
    )
    .await;
    let path = format!("{alex}/entries/{issue}");
    let progress =
        json!({"revision":one["entry"]["revision"],"status":"complete","progress":1,"total":1});
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &format!("{robin}/entries/{issue}"),
            progress.clone()
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let (status, updated) = request(&app, Method::PATCH, &path, progress.clone()).await;
    assert_eq!(status, StatusCode::OK);
    let reopened = test_app_with_pool(state.db).0;
    let reading = library(&reopened, &alex).await;
    assert_eq!(reading["lists"][0]["entry_ids"], json!([issue, next]));
    assert_eq!(reading["lists"][0]["next_id"], *next);
    assert_eq!(
        library(&reopened, &robin).await,
        json!({"entries":[other["entry"]],"lists":[]})
    );
    assert_eq!(
        request(&reopened, Method::POST, &entries, first).await,
        (StatusCode::OK, json!({"entry":updated,"replayed":true}))
    );
    assert_eq!(
        request(&reopened, Method::POST, &lists, input).await,
        (
            StatusCode::OK,
            json!({"list":reading["lists"][0],"replayed":true})
        )
    );
    let rewind =
        json!({"revision":updated["revision"],"status":"planning","progress":0,"total":null});
    assert_eq!(
        request(&reopened, Method::PATCH, &path, rewind).await.0,
        StatusCode::OK
    );
    assert_eq!(
        request(&reopened, Method::PATCH, &path, progress).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        library(&reopened, &alex).await["lists"][0]["next_id"],
        issue
    );
}

#[tokio::test]
async fn order_replacement_is_atomic_and_rejects_foreign_or_repeated_entries() {
    let app = test_app().await;
    let alex = library_path(&app, "Alex").await;
    let robin = library_path(&app, "Robin").await;
    let entries = format!("{alex}/entries");
    let created = create(
        &app,
        &format!("{alex}/lists"),
        json!({"name":"Events","request_id":"l"}),
    )
    .await;
    let id = created["list"]["id"].as_str().unwrap();
    let path = format!("{alex}/lists/{id}");
    let special = create(&app, &entries, comic("a", "Satellite", 2010, "Annual 1")).await;
    let decimal = create(&app, &entries, comic("b", "Satellite", 2010, "1.50")).await;
    assert_eq!(decimal["entry"]["issue"], "1.50");
    let foreign = create(
        &app,
        &format!("{robin}/entries"),
        comic("c", "Satellite", 2011, "1.50"),
    )
    .await;
    let a = &special["entry"]["id"];
    let b = &decimal["entry"]["id"];
    let mut previous = json!([]);
    for order in [json!([a, b]), json!([b, a])] {
        let (status, list) = request(
            &app,
            Method::PUT,
            &path,
            json!({"expected_entry_ids":previous,"entry_ids":order}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{list}");
        assert_eq!(list["next_id"], order[0]);
        previous = order;
    }
    assert_eq!(
        request(
            &app,
            Method::PUT,
            &path,
            json!({"expected_entry_ids":[a],"entry_ids":[]})
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    for bad in [json!([a, a]), json!([a, foreign["entry"]["id"]])] {
        assert!(
            request(
                &app,
                Method::PUT,
                &path,
                json!({"expected_entry_ids":previous,"entry_ids":bad})
            )
            .await
            .0
            .is_client_error()
        );
        assert_eq!(
            library(&app, &alex).await["lists"][0]["entry_ids"],
            json!([b, a])
        );
    }
    let mut input = comic("foreign-add", "Satellite", 2021, "2");
    input["list_id"] = json!(id);
    assert_eq!(
        request(&app, Method::POST, &format!("{robin}/entries"), input)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        library(&app, &robin).await["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn progress_can_reach_a_total_without_implicitly_completing_a_work() {
    let app = test_app().await;
    let alex = library_path(&app, "Alex").await;
    let path = format!("{alex}/entries");
    for (format, unit) in [
        ("book", "page"),
        ("novel", "chapter"),
        ("manga", "chapter"),
        ("light_novel", "volume"),
    ] {
        let input = json!({"title":"Orbit","format":format,"unit":unit,"request_id":format,"status":"reading","progress":3});
        let added = create(&app, &path, input.clone()).await;
        let entry = &added["entry"];
        assert!(entry["total"].is_null());
        let url = format!("{path}/{}", entry["id"].as_str().unwrap());
        let edit = json!({"revision":entry["revision"],"status":"reading","progress":4,"total":4});
        let (status, result) = request(&app, Method::PATCH, &url, edit).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(result["status"], "reading");
        assert_eq!(result["progress"], 4);
        let mut changed = input;
        changed["title"] = json!("Another title");
        assert_eq!(
            request(&app, Method::POST, &path, changed).await.0,
            StatusCode::CONFLICT
        );
    }
}

#[tokio::test]
async fn invalid_progress_and_incomplete_comic_identity_do_not_create_entries() {
    let app = test_app().await;
    let alex = library_path(&app, "Alex").await;
    assert_eq!(
        send_request(app.clone(), &alex, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    for (field, value) in [
        ("title", json!(" ")),
        ("issue", Value::Null),
        ("year", Value::Null),
        ("progress", json!(-1)),
        ("progress", json!(1)),
        ("total", json!(0)),
        ("unit", json!("film")),
        ("source", json!("anilist")),
    ] {
        let mut input = comic("retry", "Orbit", 2024, "0.5");
        input[field] = value;
        assert!(
            request(&app, Method::POST, &format!("{alex}/entries"), input)
                .await
                .0
                .is_client_error()
        );
    }
    assert_eq!(library(&app, &alex).await["entries"], json!([]));
}
