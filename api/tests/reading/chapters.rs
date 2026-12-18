use super::*;

fn mark(revision: i64, chapter: i64, completed: bool) -> Value {
    json!({"revision":revision,"chapter":chapter,"completed":completed})
}

#[tokio::test]
async fn chapters_reopen_with_gaps_and_undo_without_moving_the_bookmark() {
    let (app, state) = test_app_with_db().await;
    let base = library_path(&app, "Alex").await;
    let textbook = create(
        &app,
        &format!("{base}/entries"),
        json!({"title":"Networks","format":"book","unit":"page","status":"reading",
               "progress":40,"total":300,"request_id":"book"}),
    )
    .await;
    let entry = &textbook["entry"];
    let id = entry["id"].as_str().unwrap();
    let path = format!("{base}/entries/{id}/chapters");
    assert_eq!(
        library(&app, &path).await,
        json!({"entry_id":id,"owner_id":entry["owner_id"],"revision":0,"total":null,"completed":[],"completed_count":0,"next_chapter":1})
    );
    let (status, first) = request(&app, Method::PUT, &path, mark(0, 3, true)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["completed"], json!([3]));
    assert_eq!(first["next_chapter"], 1);
    let response = request(&app, Method::PUT, &path, mark(1, 1, true)).await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["completed"], json!([1, 3]));
    assert_eq!(response.1["completed_count"], 2);
    assert_eq!(response.1["next_chapter"], 2);
    assert_eq!(
        request(&app, Method::PUT, &path, mark(1, 1, true)).await,
        response
    );
    let reopened = test_app_with_pool(state.db).0;
    assert_eq!(library(&reopened, &path).await, response.1);
    let undo = request(&reopened, Method::PUT, &path, mark(2, 1, false)).await;
    assert_eq!(undo.0, StatusCode::OK);
    assert_eq!(undo.1["revision"], 3);
    assert_eq!(undo.1["completed"], json!([3]));
    assert_eq!(undo.1["next_chapter"], 1);
    assert_eq!(
        request(&reopened, Method::PUT, &path, mark(2, 1, false)).await,
        undo
    );
    assert_eq!(
        request(&reopened, Method::PUT, &path, mark(1, 1, true))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(library(&reopened, &base).await["entries"][0], *entry);
}

#[tokio::test]
async fn concurrent_marks_do_not_overwrite_each_other_or_finish_a_series() {
    let app = test_app().await;
    let base = library_path(&app, "Alex").await;
    let added = create(
        &app,
        &format!("{base}/entries"),
        json!({"title":"Orbit","format":"manga","unit":"chapter","request_id":"series","total":2}),
    )
    .await;
    let entry = &added["entry"];
    let url = format!("{base}/entries/{}", entry["id"].as_str().unwrap());
    let path = format!("{url}/chapters");
    let (a, b) = tokio::join!(
        request(&app, Method::PUT, &path, mark(0, 1, true)),
        request(&app, Method::PUT, &path, mark(0, 2, true))
    );
    let (winner, loser, retry) = if a.0 == StatusCode::OK {
        (a, b, 2)
    } else {
        (b, a, 1)
    };
    assert_eq!(winner.0, StatusCode::OK);
    assert_eq!(loser.0, StatusCode::CONFLICT);
    assert_eq!(library(&app, &path).await, winner.1);
    let (status, done) = request(&app, Method::PUT, &path, mark(1, retry, true)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(done["completed"], json!([1, 2]));
    assert_eq!(done["total"], 2);
    assert_eq!(done["next_chapter"], Value::Null);
    assert_eq!(library(&app, &base).await["entries"][0], *entry);
    assert_eq!(
        request(&app, Method::PUT, &path, mark(2, 3, true)).await.0,
        StatusCode::BAD_REQUEST
    );
    let shorter_total =
        json!({"revision":entry["revision"],"progress":0,"total":1,"status":"planning"});
    assert_eq!(
        request(&app, Method::PATCH, &url, shorter_total).await.0,
        StatusCode::OK
    );
    let (status, updated) = request(&app, Method::PUT, &path, mark(2, 2, false)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["total"], 1);
    assert_eq!(updated["completed"], json!([1]));
}

#[tokio::test]
async fn chapter_routes_validate_owner_entry_and_positive_integer_marks() {
    let app = test_app().await;
    let alex = library_path(&app, "Alex").await;
    let robin = library_path(&app, "Robin").await;
    let entries = format!("{alex}/entries");
    let added = create(&app,&entries,json!({"title":"Light","format":"light_novel","unit":"volume","request_id":"novel","total":1})).await;
    let id = added["entry"]["id"].as_str().unwrap();
    let issue = create(&app, &entries, comic("issue", "Green", 2020, "1")).await;
    let comic_id = issue["entry"]["id"].as_str().unwrap();
    for path in [
        format!("{robin}/entries/{id}/chapters"),
        format!("{entries}/missing/chapters"),
        format!("{entries}/{comic_id}/chapters"),
    ] {
        assert_eq!(
            request(&app, Method::GET, &path, None).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            request(&app, Method::PUT, &path, mark(0, 1, true)).await.0,
            StatusCode::NOT_FOUND
        );
    }
    let path = format!("{entries}/{id}/chapters");
    assert_eq!(
        send_request(app.clone(), &path, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    for invalid in [
        mark(0, 0, true),
        mark(0, -1, true),
        mark(-1, 1, true),
        mark(0, 2147483648, true),
        json!({"chapter":1,"completed":true}),
        json!({"revision":0,"chapter":1.5,"completed":true}),
        json!({"revision":0,"chapter":1,"completed":true,"progress":7}),
    ] {
        assert!(
            request(&app, Method::PUT, &path, invalid)
                .await
                .0
                .is_client_error()
        );
    }
    let (status, snapshot) = request(&app, Method::PUT, &path, mark(0, 7, true)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(snapshot["completed"], json!([7]));
    assert_eq!(snapshot["next_chapter"], 1);
    assert_eq!(snapshot["revision"], 1);
    assert_eq!(snapshot["total"], Value::Null);
}
