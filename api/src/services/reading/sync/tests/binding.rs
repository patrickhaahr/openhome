use super::*;
use crate::services::reading::imports;

async fn catalog_entry(h: &Harness, applied: bool) {
    sqlx::query("INSERT INTO reading_entries
       (id,owner_id,title,format,unit,status,progress,total,catalog_source,catalog_work_id,catalog_applied)
       VALUES ('picked','a','Moonlight','manga','chapter','reading',4,12,'anilist','101',?)")
       .bind(applied)
       .execute(&h.db)
       .await
       .unwrap();
}

#[tokio::test]
async fn first_contact_preserves_progress_on_both_sides_without_duplicating_the_work() {
    let h = Harness::new().await;
    catalog_entry(&h, true).await;
    h.account.lock().unwrap().progress = 7;
    h.connect("a").await;
    h.tick().await;
    h.tick().await;
    assert_eq!(h.phase("a").await["conflicts"][0]["progress"], 7);
    let entries = h.library("a").await;
    assert_eq!(entries.as_array().unwrap().len(), 1);
    assert_eq!(entries[0]["id"], "picked");
    assert_eq!(entries[0]["progress"], 4);
    assert_eq!(h.account.lock().unwrap().saves, 0);
}

#[tokio::test]
async fn a_selection_creates_membership_once_then_uses_the_library_entry_id() {
    let h = Harness::new().await;
    catalog_entry(&h, true).await;
    h.account.lock().unwrap().scenario = Scenario::Missing;
    h.tick().await;
    assert!(h.server.received_requests().await.unwrap().is_empty());
    h.connect("a").await;
    h.tick().await;
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().saves, 1);
    assert_eq!(h.account.lock().unwrap().progress, 4);
    h.edit("complete", 12).await;
    h.tick().await;
    assert_eq!(h.account.lock().unwrap().saves, 2);
    assert!(h.account.lock().unwrap().complete);
    assert_eq!(h.library("a").await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn excluded_remote_status_and_metadata_only_matches_never_trigger_creation() {
    for (applied, scenario) in [(true, Scenario::Excluded), (false, Scenario::Missing)] {
        let h = Harness::new().await;
        catalog_entry(&h, applied).await;
        h.account.lock().unwrap().scenario = scenario;
        h.connect("a").await;
        h.tick().await;
        assert_eq!(h.account.lock().unwrap().saves, 0);
        h.call("DELETE", "a", "/connections/anilist", Value::Null, 204)
            .await;
        h.account.lock().unwrap().scenario = Scenario::Missing;
        h.tick().await;
        assert_eq!(h.account.lock().unwrap().saves, 0);
        assert_eq!(h.library("a").await[0]["progress"], 4);
        h.connect("a").await;
        h.tick().await;
        assert_eq!(h.account.lock().unwrap().saves, 0);
    }
}

#[tokio::test]
async fn edition_mismatch_blocks_writes_and_progress_resolution_even_if_page_counts_match() {
    let h = Harness::new().await;
    sqlx::query("INSERT INTO reading_entries
       (id,owner_id,title,format,unit,status,progress,total,catalog_source,catalog_work_id,catalog_edition_id,catalog_applied)
       VALUES ('picked','a','North Wind','book','page','reading',4,320,'hardcover','55','551',1)")
       .execute(&h.db)
       .await
       .unwrap();
    h.call("PUT", "a", "/connections/hardcover", json!({}), 204)
        .await;
    hardcover_pull(&h, 552, 28).await;
    let connections = h.call("GET", "a", "/connections", Value::Null, 200).await;
    let conflict = &connections[1]["conflicts"][0];
    assert_eq!(conflict["edition_mismatch"], true);
    assert_eq!(conflict["remote_edition_id"], "552");
    h.call(
        "POST",
        "a",
        "/connections/hardcover/resolve",
        json!({"entry_id":"picked","choice":"remote","conflict_id":conflict["conflict_id"]}),
        409,
    )
    .await;
    assert_eq!(h.library("a").await[0]["progress"], 4);
}

#[tokio::test]
async fn an_unconfirmed_membership_cannot_move_to_a_different_account() {
    let h = Harness::new().await;
    catalog_entry(&h, true).await;
    h.account.lock().unwrap().scenario = Scenario::Excluded;
    h.connect("a").await;
    h.tick().await;
    h.call("DELETE", "a", "/connections/anilist", Value::Null, 204)
        .await;
    h.account.lock().unwrap().scenario = Scenario::Missing;
    Mock::given(path("/anilist"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":{
            "Viewer":{"id":88},"Page":{"pageInfo":{"hasNextPage":false},"mediaList":[]}
        }})))
        .with_priority(1)
        .expect(2)
        .mount(&h.server)
        .await;
    h.connect("a").await;
    h.tick().await;
    assert_eq!(h.library("a").await[0]["external_id"], "77:101");
}

#[tokio::test]
async fn migrated_hardcover_entries_learn_the_original_edition_before_later_changes() {
    let h = Harness::new().await;
    sqlx::query("INSERT INTO reading_entries
       (id,owner_id,title,format,unit,status,progress,total,source,external_id,catalog_source,catalog_work_id)
       VALUES ('legacy','a','North Wind','book','page','reading',4,320,'hardcover','9:55','hardcover','55')")
       .execute(&h.db)
       .await
       .unwrap();
    sqlx::query(
        "INSERT INTO reading_sync_points(entry_id,status,progress) VALUES ('legacy','reading',4)",
    )
    .execute(&h.db)
    .await
    .unwrap();
    h.call("PUT", "a", "/connections/hardcover", json!({}), 204)
        .await;
    hardcover_pull(&h, 551, 4).await;
    hardcover_pull(&h, 552, 28).await;
    let connections = h.call("GET", "a", "/connections", Value::Null, 200).await;
    assert_eq!(connections[1]["conflicts"][0]["edition_mismatch"], true);
    assert_eq!(h.library("a").await[0]["progress"], 4);
}

async fn hardcover_pull(h: &Harness, edition: i64, pages: i64) {
    Mock::given(path("/hardcover"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data":{"me":[{
                "id":9,"user_books":[{"id":91,"book_id":55,"status_id":2,
                    "book":{"title":"North Wind","pages":320},
                    "edition":{"id":edition,"pages":320,"isbn_13":"9780306406157"},
                    "user_book_reads":[{"id":88,"progress_pages":pages,
                        "edition":{"id":edition,"pages":320,"isbn_13":"9780306406157"},"finished_at":null}]
                }]
            }]}})),
        )
        .up_to_n_times(1)
        .expect(1)
        .mount(&h.server)
        .await;
    sqlx::query("UPDATE reading_connections SET next_at=0")
        .execute(&h.db)
        .await
        .unwrap();
    worker::poll(&h.db, &h.providers, "hardcover")
        .await
        .unwrap();
}

#[tokio::test]
async fn exact_goodreads_isbn_binds_once_and_preserves_a_readers_progress_on_reimport() {
    let h = Harness::new().await;
    let export = "Book Id,Title,Exclusive Shelf,Number of Pages,ISBN13\n91,Alternate title,currently-reading,320,9780306406157\n";
    imports::goodreads(&h.db, "a", export).await.unwrap();
    let before = h.library("a").await;
    h.edit("reading", 12).await;
    h.call("PUT", "a", "/connections/hardcover", json!({}), 204)
        .await;
    hardcover_pull(&h, 551, 28).await;
    let replay = imports::goodreads(&h.db, "a", export).await.unwrap();
    assert_eq!(replay["added"], 0);
    let entries = h.library("a").await;
    assert_eq!(entries.as_array().unwrap().len(), 1);
    assert_eq!(entries[0]["id"], before[0]["id"]);
    assert_eq!(entries[0]["external_id"], "9:55");
    assert_eq!(entries[0]["progress"], 12);
    let connections = h.call("GET", "a", "/connections", Value::Null, 200).await;
    assert_eq!(connections[1]["conflicts"][0]["progress"], 28);
}

#[tokio::test]
async fn ambiguous_isbns_and_different_selected_editions_remain_local() {
    for ambiguous in [true, false] {
        let h = Harness::new().await;
        let mut export =
            "Book Id,Title,Exclusive Shelf,ISBN13\n91,North Wind,to-read,9780306406157\n"
                .to_string();
        if ambiguous {
            export.push_str("92,North Wind,to-read,9780306406157\n");
        }
        imports::goodreads(&h.db, "a", &export).await.unwrap();
        if !ambiguous {
            sqlx::query("UPDATE reading_entries SET catalog_source='hardcover',catalog_work_id='55',catalog_edition_id='552'")
                .execute(&h.db).await.unwrap();
        }
        h.call("PUT", "a", "/connections/hardcover", json!({}), 204)
            .await;
        hardcover_pull(&h, 551, 28).await;
        let entries = h.library("a").await;
        assert_eq!(
            entries
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["source"] == "goodreads")
                .count(),
            if ambiguous { 2 } else { 1 }
        );
    }
}

#[tokio::test]
async fn goodreads_import_after_sync_joins_the_clean_remote_copy() {
    let h = Harness::new().await;
    h.call("PUT", "a", "/connections/hardcover", json!({}), 204)
        .await;
    hardcover_pull(&h, 551, 28).await;
    let export = "Book Id,Title,Exclusive Shelf,Number of Pages,ISBN13\n91,Alternate title,read,320,9780306406157\n";
    imports::goodreads(&h.db, "a", export).await.unwrap();
    hardcover_pull(&h, 551, 28).await;
    let entries = h.library("a").await;
    assert_eq!(entries.as_array().unwrap().len(), 1);
    assert_eq!(entries[0]["status"], "complete");
    let connections = h.call("GET", "a", "/connections", Value::Null, 200).await;
    assert_eq!(connections[1]["conflicts"][0]["progress"], 28);
    assert_eq!(
        imports::goodreads(&h.db, "a", export).await.unwrap()["added"],
        0
    );
}

#[tokio::test]
async fn chapters_survive_pulls_and_union_when_a_goodreads_import_adopts_a_linked_book() {
    let h = Harness::new().await;
    h.call("PUT", "a", "/connections/hardcover", json!({}), 204)
        .await;
    hardcover_pull(&h, 551, 28).await;
    let linked = &h.library("a").await[0];
    let path = format!("/entries/{}/chapters", linked["id"].as_str().unwrap());
    let marked = h
        .call(
            "PUT",
            "a",
            &path,
            json!({"revision":0,"chapter":3,"completed":true}),
            200,
        )
        .await;
    hardcover_pull(&h, 551, 42).await;
    assert_eq!(h.library("a").await[0]["progress"], 42);
    assert_eq!(h.call("GET", "a", &path, Value::Null, 200).await, marked);
    let export = "Book Id,Title,Exclusive Shelf,Number of Pages,ISBN13\n91,Alternate title,read,320,9780306406157\n";
    imports::goodreads(&h.db, "a", export).await.unwrap();
    let local = &h.library("a").await[0];
    let local_path = format!("/entries/{}/chapters", local["id"].as_str().unwrap());
    h.call(
        "PUT",
        "a",
        &local_path,
        json!({"revision":0,"chapter":1,"completed":true}),
        200,
    )
    .await;
    hardcover_pull(&h, 551, 42).await;
    let merged = h.call("GET", "a", &local_path, Value::Null, 200).await;
    assert_eq!(merged["completed"], json!([1, 3]));
    assert_eq!(merged["revision"], 2);
    h.call("GET", "a", &path, Value::Null, 404).await;
}
