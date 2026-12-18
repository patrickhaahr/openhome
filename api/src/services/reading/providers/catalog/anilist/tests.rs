use super::*;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, header, method},
};

async fn server(variables: Value, data: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer synthetic"))
        .and(body_partial_json(json!({"variables": variables})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":data})))
        .expect(1)
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn search_keeps_distinct_works_with_the_same_title_and_skips_missing_identity() {
    let server = server(
        json!({"q":"Moonlight Express"}),
        json!({"Page":{"media":[
            {"id":101,"format":"MANGA","title":{"userPreferred":"Moonlight Express"},
             "chapters":12,"volumes":2,"startDate":{"year":2024,"month":2,"day":12}},
            {"id":102,"format":"NOVEL","title":{"romaji":"Moonlight Express"},
             "chapters":null,"volumes":4,"startDate":{"year":2021}},
            {"format":"MANGA","title":{"userPreferred":"No ID"}},
            {"id":103,"format":"MANGA","title":null},
            null
        ]}}),
    )
    .await;
    let works = search(
        &Client::new(),
        &server.uri(),
        "synthetic",
        "Moonlight Express",
    )
    .await
    .unwrap();
    assert_eq!(works.len(), 2);
    assert_eq!(works[0].title, works[1].title);
    assert_eq!(works[0].external_id, "101");
    assert_eq!(works[0].unit, "chapter");
    assert_eq!(works[0].chapters, Some(12));
    assert_eq!(works[0].release_date.as_deref(), Some("2024-02-12"));
    assert_eq!(works[1].external_id, "102");
    assert_eq!(works[1].unit, "volume");
    assert_eq!(works[1].volumes, Some(4));
    assert_eq!(works[1].release_date.as_deref(), Some("2021"));
    assert!(works[1].cover_url.is_none());
}

#[tokio::test]
async fn detail_maps_creators_and_sequels_without_spoiler_tags() {
    let server = server(
        json!({"id":101}),
        json!({"Media":{
            "id":101,"format":"ONE_SHOT","title":{"english":"Moonlight Express"},
            "status":"FINISHED","averageScore":82,"genres":["Fantasy"],
            "description":"An imaginary train journey.",
            "coverImage":{"large":"https://s4.anilist.co/cover.jpg"},
            "bannerImage":"https://s4.anilist.co/banner.jpg",
            "staff":{"edges":[
                {"role":"Story & Art","node":{"name":{"full":"Nao Aoki"}}},
                {"role":"Original Story","node":{"name":{"full":"Nao Aoki"}}},
                {"role":"Illustration","node":{"name":{"full":"Haru Tanaka"}}},
                {"role":"Translator","node":{"name":{"full":"Ana"}}}
            ]},
            "tags":[{"name":"Trains"},{"name":"Twist","isGeneralSpoiler":true},
                    {"name":"Missing","isMediaSpoiler":true}],
            "relations":{"edges":[{"relationType":"SEQUEL","node":{"id":103,
                "title":{"userPreferred":"Dawn Station"}}},null]}
        }}),
    )
    .await;
    let work = detail(&Client::new(), &server.uri(), "synthetic", 101, None)
        .await
        .unwrap();
    assert_eq!(work.authors, ["Nao Aoki"]);
    assert_eq!(work.artists, ["Nao Aoki", "Haru Tanaka"]);
    assert_eq!(work.relations, ["SEQUEL · Dawn Station (AniList 103)"]);
    assert_eq!(work.tags, ["Trains"]);
    assert_eq!(work.genres, ["Fantasy"]);
    assert_eq!(work.score, Some(82.0));
    assert_eq!(work.publishing_status.as_deref(), Some("FINISHED"));
    assert!(work.cover_url.is_some() && work.banner_url.is_some());
}

#[tokio::test]
async fn mismatched_work_id_is_rejected() {
    let server = server(
        json!({"id":101}),
        json!({"Media":{
            "id":102,"format":"MANGA","title":{"romaji":"Another"}
        }}),
    )
    .await;
    assert!(matches!(
        detail(&Client::new(), &server.uri(), "synthetic", 101, None).await,
        Err(Failure::Invalid)
    ));
}
