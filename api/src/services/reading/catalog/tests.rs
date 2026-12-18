use super::*;
use crate::services::{
    integrations::vault,
    reading::{add_entry, library},
};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, path},
};

async fn setup() -> (SqlitePool, MockServer, Providers) {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    sqlx::query("INSERT INTO household_users (id,name) VALUES ('a','Alex'),('b','Robin')")
        .execute(&db)
        .await
        .unwrap();
    let server = MockServer::start().await;
    let providers = Providers::fixture(&server.uri());
    (db, server, providers)
}

fn issue() -> Value {
    json!({"id":40,"number":"40","series":{"name":"Cloud","year_began":2012},"desc":"<i>Signal</i> &amp; echo<script>bad()</script>","image":"https://static.metron.cloud@attacker.example/file"})
}

#[tokio::test]
async fn enrich_and_refresh_preserve_corrections_and_last_good_metadata_on_failure() {
    let (db, server, providers) = setup().await;
    vault::test_session(&db, "a").await;
    vault::save(
        &db,
        "a",
        "metron",
        &vault::Credential {
            token: "personal".into(),
            username: None,
            refresh: None,
            expires_at: None,
        },
    )
    .await
    .unwrap();
    let (entry,_)=add_entry(&db,"a",serde_json::from_value(json!({"request_id":"manual","format":"comic","title":"Cloud","year":2012,"issue":"40","unit":"issue","status":"complete","progress":1})).unwrap()).await.unwrap();
    Mock::given(path("/metron/"))
        .and(header("Authorization", "Bearer personal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results":[issue()]})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/metron/40/"))
        .and(header("Authorization", "Bearer personal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(issue()))
        .expect(1)
        .mount(&server)
        .await;
    refresh::refresh(&db, &providers).await.unwrap();
    let saved = library(&db, "a").await.unwrap().entries.pop().unwrap();
    let meta = saved.metadata.unwrap();
    assert_eq!(meta["synopsis"], "Signal & echo");
    assert!(meta.get("cover_url").is_none());
    assert_eq!(saved.revision, entry.revision);
    let edit =
        |value: Value| serde_json::from_value(json!({"revision":1,"overrides":value})).unwrap();
    assert!(
        correct(
            &db,
            "a",
            &entry.id,
            edit(json!({"cover_url":"javascript:alert(1)"}))
        )
        .await
        .is_err()
    );
    correct(&db, "a", &entry.id, edit(json!({"title":"My cloud"})))
        .await
        .unwrap();
    server.verify().await;
    server.reset().await;
    for response in [ResponseTemplate::new(200).set_body_json(json!({"id":40,"number":"40","series":{"name":"Cloud","year_began":2012},"desc":"Revised"})),ResponseTemplate::new(429).insert_header("Retry-After","300")]{
        Mock::given(path("/metron/40/")).respond_with(response).expect(1).mount(&server).await;
        sqlx::query("UPDATE reading_entries SET refresh_at=0").execute(&db).await.unwrap();
        refresh::refresh(&db,&providers).await.unwrap();
        let saved=library(&db,"a").await.unwrap().entries.pop().unwrap();
        assert_eq!(saved.status,"complete");
        assert_eq!(saved.revision,2);
        let meta=saved.metadata.unwrap();
        assert_eq!(meta["title"],"My cloud");
        assert_eq!(meta["synopsis"],"Revised");
        server.verify().await;
        server.reset().await;
    }
    let catalog = Catalog {
        db: &db,
        providers: &providers,
        owner: "b",
        provider: "metron",
    };
    assert!(matches!(
        catalog.search("Cloud").await,
        Err(AppError::ServiceUnavailable(_))
    ));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn retry_reuses_the_entry_without_network_or_progress_reversion() {
    let (db, server, providers) = setup().await;
    Mock::given(path("/metron/40/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(issue()))
        .expect(2)
        .mount(&server)
        .await;
    let input = |key: &str| {
        serde_json::from_value(json!({"request_id":key,"provider":"metron","external_id":"40"}))
            .unwrap()
    };
    let (entry, _) = apply(&db, &providers, "a", input("first")).await.unwrap();
    let (again, _) = apply(&db, &providers, "a", input("again")).await.unwrap();
    assert_eq!(entry.id, again.id);
    sqlx::query("UPDATE reading_entries SET status='complete',progress=1")
        .execute(&db)
        .await
        .unwrap();
    let (saved, replayed) = apply(&db, &providers, "a", input("first")).await.unwrap();
    assert!(replayed);
    assert_eq!(saved.status, "complete");
    assert!(library(&db, "b").await.unwrap().entries.is_empty());
    assert_eq!(library(&db, "a").await.unwrap().entries.len(), 1);
}

#[tokio::test]
async fn never_attach_page_counts_to_chapter_progress() {
    let (db, server, providers) = setup().await;
    let (entry,_)=add_entry(&db,"a",serde_json::from_value(json!({"request_id":"manual","format":"book","title":"Cloud","unit":"chapter","status":"reading","progress":2})).unwrap()).await.unwrap();
    sqlx::query("UPDATE reading_entries SET catalog_source='hardcover',catalog_work_id='5'")
        .execute(&db)
        .await
        .unwrap();
    Mock::given(path("/hardcover"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":{"books":[{"id":5,"title":"Cloud","pages":250}]}})),
        )
        .mount(&server)
        .await;
    let input = serde_json::from_value(
        json!({"request_id":"apply","provider":"hardcover","external_id":"5"}),
    )
    .unwrap();
    assert!(matches!(
        apply(&db, &providers, "a", input).await,
        Err(AppError::Conflict(_))
    ));
    let saved = library(&db, "a").await.unwrap().entries.pop().unwrap();
    assert_eq!(saved.id, entry.id);
    assert_eq!(saved.total, None);
}

#[tokio::test]
async fn linking_a_finished_goodreads_work_keeps_its_id_and_both_histories() {
    let (db, server, providers) = setup().await;
    let export = "Book Id,Title,Exclusive Shelf,Number of Pages\n99,Cloud,read,320";
    crate::services::reading::imports::goodreads(&db, "a", export)
        .await
        .unwrap();
    let local = library(&db, "a").await.unwrap().entries.pop().unwrap();
    Mock::given(path("/hardcover"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"data":{"books":[{"id":5,"title":"Cloud","editions":[{"id":55,"pages":300}]}]}}),
        ))
        .mount(&server)
        .await;
    let link = |key: &str| {
        serde_json::from_value(json!({"request_id":key,"provider":"hardcover","external_id":"5","edition_id":"55","entry_id":local.id,"revision":1})).unwrap()
    };
    sqlx::query("INSERT INTO reading_connections(owner_id,provider,generation,account) VALUES('a','hardcover','one','7')").execute(&db).await.unwrap();
    sqlx::query("INSERT INTO reading_entries(id,owner_id,title,format,unit,status,progress,total,source,external_id,catalog_source,catalog_work_id,catalog_edition_id) VALUES('import','a','Cloud','book','page','reading',40,300,'hardcover','7:5','hardcover','5','55')").execute(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO reading_sync_points(entry_id,status,progress) VALUES('import','reading',40)",
    )
    .execute(&db)
    .await
    .unwrap();
    let (entry, _) = apply(&db, &providers, "a", link("merge")).await.unwrap();
    assert_eq!(entry.id, local.id);
    assert_eq!(entry.progress, 300);
    assert_eq!(entry.status, "complete");
    assert_eq!(entry.external_id.as_deref(), Some("7:5"));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT progress FROM reading_conflicts WHERE owner_id='a'")
            .fetch_one(&db)
            .await
            .unwrap(),
        40
    );
    crate::services::reading::imports::goodreads(&db, "a", export)
        .await
        .unwrap();
    assert_eq!(library(&db, "a").await.unwrap().entries.len(), 1);
}

#[tokio::test]
async fn refresh_updates_unknown_totals_on_selected_works_without_progress_changes() {
    let (db, server, providers) = setup().await;
    sqlx::query("INSERT INTO reading_entries(id,owner_id,title,format,unit,status,progress,catalog_source,catalog_work_id,catalog_applied) VALUES('chosen','a','Sky','manga','chapter','reading',3,'anilist','12',1)").execute(&db).await.unwrap();
    Mock::given(path("/anilist")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":{"Media":{"id":12,"title":{"userPreferred":"Sky"},"format":"MANGA","chapters":10}}}))).mount(&server).await;
    refresh::refresh(&db, &providers).await.unwrap();
    let entry = library(&db, "a").await.unwrap().entries.pop().unwrap();
    assert_eq!(entry.total, Some(10));
    assert_eq!(entry.progress, 3);
    assert_eq!(entry.revision, 2);
}
