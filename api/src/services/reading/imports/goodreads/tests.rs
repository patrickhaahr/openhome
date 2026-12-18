use super::*;
use sqlx::sqlite::SqlitePoolOptions;

async fn database() -> SqlitePool {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    sqlx::query("INSERT INTO household_users (id, name) VALUES ('a','Alex'), ('b','Robin')")
        .execute(&db)
        .await
        .unwrap();
    db
}

#[tokio::test]
async fn reimport_keeps_local_corrections_and_each_owners_library() {
    let db = database().await;
    let export = concat!(
        "\u{feff}Book Id,Title,Exclusive Shelf,Number of Pages,My Review\r\n",
        "9,\"One, Two\",read,310,\"line 1\r\nline 2\"\r\n",
        "10,Three,currently-reading,,\r\n",
        "11,Four,to-read,0,\r\n",
        "12,Five,paused,,\r\n"
    );
    for owner in ["a", "b"] {
        assert_eq!(
            goodreads(&db, owner, export).await.unwrap(),
            json!({"added":3,"skipped":1})
        );
    }
    sqlx::query(
        "UPDATE reading_entries SET status='reading', progress=14
             WHERE owner_id='a' AND external_id='9'",
    )
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(
        goodreads(&db, "a", export).await.unwrap(),
        json!({"added":0,"skipped":4})
    );
    let rows: Vec<(String, String, i64, Option<i64>)> = sqlx::query_as(
        "SELECT title, status, progress, total FROM reading_entries ORDER BY owner_id, rowid",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(rows.len(), 6);
    assert_eq!(
        rows[0],
        ("One, Two".into(), "reading".into(), 14, Some(310))
    );
    assert_eq!(rows[1], ("Three".into(), "reading".into(), 0, None));
    assert_eq!(rows[2], ("Four".into(), "planning".into(), 0, None));
    assert_eq!(
        rows[3],
        ("One, Two".into(), "complete".into(), 310, Some(310))
    );
}

#[tokio::test]
async fn malformed_exports_do_not_leave_partial_imports() {
    let db = database().await;
    for csv in [
        "Title,Exclusive Shelf\nUnknown,read",
        "Book Id,Title,Exclusive Shelf\n2,First,read\n,Second,read",
    ] {
        assert!(matches!(
            goodreads(&db, "a", csv).await,
            Err(AppError::Validation(_))
        ));
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM reading_entries")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn metadata_survives_linking_and_sparse_reimports() {
    let db = database().await;
    let basic = "Book Id,Title,Exclusive Shelf\n9,The Glass Harbour,to-read\n";
    goodreads(&db, "a", basic).await.unwrap();
    sqlx::query(
        "UPDATE reading_entries SET source='hardcover', external_id='10:55',
                 status='reading', progress=14, total=330 WHERE owner_id='a'",
    )
    .execute(&db)
    .await
    .unwrap();
    let full = concat!(
        "Book Id,Title,Exclusive Shelf,Number of Pages,Author,Additional Authors,",
        "Publisher,Year Published,Original Publication Year,Average Rating,My Rating,",
        "Binding,ISBN,ISBN13,My Review\n",
        r#"9,The Glass Harbour,read,320,Mira Holt,"A. Bell, Sam Cole",Northern,2024,2021,4.2,3,Paperback,"=""0306406152""","=""9780000000552""",Secret"#
    );
    for export in [full, basic] {
        assert_eq!(
            goodreads(&db, "a", export).await.unwrap(),
            json!({"added":0,"skipped":1})
        );
    }
    let (progress, total, id, metadata): (i64, i64, String, String) =
        sqlx::query_as("SELECT progress,total,external_id,goodreads_metadata FROM reading_entries")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!((progress, total, id), (14, 330, "10:55".into()));
    assert_eq!(
        serde_json::from_str::<Value>(&metadata).unwrap(),
        json!({
            "provider":"goodreads", "external_id":"9", "format":"book", "title":"The Glass Harbour",
            "unit":"page", "authors":["Mira Holt","A. Bell","Sam Cole"],"publisher":"Northern",
            "release_date":"2024", "score":4.2, "edition":"Paperback", "isbn":"9780000000552","pages":320
        })
    );
}

#[tokio::test]
async fn ignores_invalid_optional_fields_and_uses_valid_fallbacks() {
    let db = database().await;
    let csv = concat!(
        "Book Id,Title,Exclusive Shelf,Year Published,Original Publication Year,Average Rating,ISBN13,ISBN\n",
        "9,Stars,read,,2009,NaN,9780000000559,0-306-40615-2"
    );
    goodreads(&db, "a", csv).await.unwrap();
    let row: String = sqlx::query_scalar("SELECT goodreads_metadata FROM reading_entries")
        .fetch_one(&db)
        .await
        .unwrap();
    let details: Value = serde_json::from_str(&row).unwrap();
    assert_eq!(details["isbn"], "0306406152");
    assert_eq!(details["release_date"], "2009");
    assert!(details.get("score").is_none());
}
