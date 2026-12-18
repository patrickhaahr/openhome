use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path, query_param},
};

use super::*;

fn client(server: &MockServer) -> Client {
    Client::new(
        &Providers::fixture(&server.uri()),
        "example".into(),
        "client".into(),
    )
    .unwrap()
}

async fn get(server: &MockServer, route: &str, body: Value) {
    let mut mock = Mock::given(method("GET")).and(path(format!("/trakt/{route}")));
    let mut response = ResponseTemplate::new(200);
    if route.starts_with("sync/") {
        let shows = route == "sync/watched/shows";
        let limit = if shows { "100" } else { "250" };
        mock = mock
            .and(query_param("page", "1"))
            .and(query_param("limit", limit));
        if shows {
            mock = mock.and(query_param("extended", "progress"));
        }
        response = response
            .insert_header("x-pagination-page", "1")
            .insert_header("x-pagination-page-count", "1")
            .insert_header(
                "x-pagination-item-count",
                body.as_array().unwrap().len().to_string(),
            );
    }
    mock.respond_with(response.set_body_json(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn uuid_and_headers_identify_the_authorized_account() {
    let server = MockServer::start().await;
    Mock::given(path("/trakt/users/settings"))
        .and(header("Authorization", "Bearer example"))
        .and(header("trakt-api-key", "client"))
        .and(header("trakt-api-version", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "user":{"username":"changeable", "ids":{"uuid":"stable"}}
        })))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(client(&server).account().await.unwrap(), "stable");
}

#[tokio::test]
async fn watched_series_need_ended_status_and_exact_episode_coverage_including_hidden_seasons() {
    let server = MockServer::start().await;
    get(
        &server,
        "sync/watchlist/movies",
        json!([
            {"movie":{"title":"Same ID", "ids":{"tmdb":1}}},
            {"movie":{"title":"No match", "ids":{"tmdb":null}}}
        ]),
    )
    .await;
    get(&server, "sync/watched/movies", json!([
        {"movie":{"title":"Same ID", "ids":{"tmdb":1}},"plays":2,"last_watched_at":"2026-03-04T00:00:00Z"}
    ])).await;
    get(&server, "sync/watchlist/shows", json!([])).await;
    let show = |id: i64, status: &str| {
        json!({
            "show":{"title":"Mountains","ids":{"tmdb":id,"trakt":id},"status":status,"aired_episodes":2},
            "seasons":[
                {"number":0,"episodes":[{"number":1,"plays":1}]},
                {"number":1,"episodes":[{"number":1,"plays":2},{"number":2,"plays":1}]}
            ]
        })
    };
    get(
        &server,
        "sync/watched/shows",
        json!([
            show(1, "ended"),
            show(2, "returning series"),
            show(3, "ended")
        ]),
    )
    .await;
    for (id, second) in [(1, 2), (3, 3)] {
        Mock::given(path(format!("/trakt/shows/{id}/progress/watched")))
            .and(query_param("hidden", "true"))
            .and(query_param("specials", "false"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "aired":2,"completed":2,"seasons":[{"number":1,"episodes":[
                    {"number":1,"completed":true},{"number":second,"completed":true}
                ]}]
            })))
            .expect(1)
            .mount(&server)
            .await;
    }
    let api = client(&server);
    let entries = api.pull().await.unwrap();
    assert_eq!(entries.len(), 4);
    assert!(entries[0].planned && entries[0].completed);
    assert_eq!(entries[0].watched_at.as_deref(), Some("2026-03-04"));
    assert!(entries[1].completed);
    assert_eq!(entries[1].episodes.len(), 2);
    assert!(!entries[2].completed);
    assert!(!entries[3].completed);
    get(
        &server,
        "search/tmdb/1",
        json!([{"type":"show","show":{"ids":{"tmdb":1,"trakt":333}}}]),
    )
    .await;
    get(
        &server,
        "sync/history/shows/333",
        json!([{"show":{"ids":{"tmdb":1}},"episode":{"season":1,"number":2}}]),
    )
    .await;
    assert!(
        api.watched(
            MediaKind::Series,
            1,
            Action::Episode(Episode {
                season: 1,
                episode: 2
            })
        )
        .await
        .unwrap()
    );
    assert!(
        !api.watched(
            MediaKind::Series,
            1,
            Action::Episode(Episode {
                season: 1,
                episode: 3
            })
        )
        .await
        .unwrap()
    );
}

#[tokio::test]
async fn partial_lists_and_malformed_histories_cannot_authorize_new_writes() {
    let server = MockServer::start().await;
    Mock::given(path("/trakt/sync/watchlist/movies"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("x-pagination-item-count", "12")
                .set_body_json(json!([])),
        )
        .mount(&server)
        .await;
    get(
        &server,
        "search/tmdb/1",
        json!([{"type":"show","show":{"ids":{"tmdb":1,"trakt":333}}}]),
    )
    .await;
    get(
        &server,
        "sync/history/shows/333",
        json!([{"show":{"ids":{"tmdb":1},"title":"No detail"}}]),
    )
    .await;
    let api = client(&server);
    assert_eq!(api.pull().await.unwrap_err(), Failure::Invalid);
    assert_eq!(
        api.watched(
            MediaKind::Series,
            1,
            Action::Episode(Episode {
                season: 1,
                episode: 1
            })
        )
        .await,
        Err(Failure::Invalid)
    );
}

#[tokio::test]
async fn sends_only_the_explicit_episode_and_never_retries_an_ambiguous_play() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/trakt/sync/history"))
        .and(body_json(json!({"shows":[{"ids":{"tmdb":2},"seasons":[
            {"number":3,"episodes":[{"number":4,"watched_at":"unknown"}]}
        ]}]})))
        .respond_with(ResponseTemplate::new(502))
        .expect(1)
        .mount(&server)
        .await;
    let api = client(&server);
    assert_eq!(
        api.push(MediaKind::Series, 2, Action::Movie).await,
        Err(Failure::Invalid)
    );
    assert_eq!(
        api.push(
            MediaKind::Series,
            2,
            Action::Episode(Episode {
                season: 3,
                episode: 4
            })
        )
        .await,
        Err(Failure::Uncertain)
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn rate_limits_and_missing_items_have_distinct_outcomes() {
    let server = MockServer::start().await;
    Mock::given(path("/trakt/sync/watchlist/remove"))
        .and(body_json(json!({"movies":[{"ids":{"tmdb":1}}]})))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "91"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/trakt/sync/history"))
        .respond_with(ResponseTemplate::new(201).set_body_json(
            json!({"added":{"movies":0},"not_found":{"movies":[{"ids":{"tmdb":2}}]}}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let api = client(&server);
    assert_eq!(
        api.push(MediaKind::Movie, 1, Action::Unplan).await,
        Err(Failure::Retry(91))
    );
    assert_eq!(
        api.push(MediaKind::Movie, 2, Action::Movie).await,
        Err(Failure::Invalid)
    );
}

#[tokio::test]
async fn effective_page_size_can_be_smaller_than_requested_and_epoch_is_unknown() {
    let server = MockServer::start().await;
    for page in [1, 2] {
        Mock::given(path("/trakt/sync/watched/movies"))
            .and(query_param("page",page.to_string())).and(query_param("limit","250"))
            .respond_with(ResponseTemplate::new(200).insert_header("x-pagination-page",page.to_string())
                .insert_header("x-pagination-page-count","2").insert_header("x-pagination-item-count","2")
                .set_body_json(json!([{"movie":{"title":"Episode","ids":{"tmdb":page}},"plays":1,"last_watched_at":"1970-01-01T00:00:00.000Z"}])))
            .expect(1).mount(&server).await;
    }
    for route in [
        "sync/watchlist/movies",
        "sync/watchlist/shows",
        "sync/watched/shows",
    ] {
        get(&server, route, json!([])).await;
    }
    let entries = client(&server).pull().await.unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].tmdb, 2);
    assert_eq!(entries[1].watched_at, None);
}

#[tokio::test]
async fn changed_page_totals_abort_merge_and_account_limit_is_distinct() {
    let server = MockServer::start().await;
    for page in [1, 2] {
        Mock::given(path("/trakt/sync/watchlist/movies"))
            .and(query_param("page", page.to_string()))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("x-pagination-page", page.to_string())
                    .insert_header("x-pagination-page-count", "2")
                    .insert_header("x-pagination-item-count", (page + 1).to_string())
                    .set_body_json(json!([{"movie":{"title":"Episode","ids":{"tmdb":page}}}])),
            )
            .expect(1)
            .mount(&server)
            .await;
    }
    Mock::given(path("/trakt/sync/watchlist"))
        .respond_with(ResponseTemplate::new(420))
        .expect(1)
        .mount(&server)
        .await;
    let api = client(&server);
    assert_eq!(api.pull().await.unwrap_err(), Failure::Invalid);
    assert_eq!(
        api.push(MediaKind::Movie, 1, Action::Plan).await,
        Err(Failure::Limit)
    );
}
