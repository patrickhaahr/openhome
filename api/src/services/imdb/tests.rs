use super::*;
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, path, query_param},
};

const EXPORT: &str = "\u{feff}Position,Const,Title,Title Type,Description\r\n\
    1,tt1234567,\"Orbit, Home\",Movie,Private note\r\n\
    2,tt1234567,Duplicate,Movie,\r\n\
    3,tt7654321,Atlas,TV Series,\r\n\
    4,tt0000001,Pilot,TV Episode,\r\n\
    5,tt0000002,Ambiguous,TV Mini Series,\r\n";

fn request(csv: &str, apply: bool) -> Import {
    Import {
        csv: csv.into(),
        apply,
    }
}

async fn setup() -> (SqlitePool, MockServer, TmdbService) {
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
    let provider = TmdbService::new("fixture", server.uri().parse().unwrap()).unwrap();
    (db, server, provider)
}

#[tokio::test]
async fn preview_matches_exact_ids_and_apply_skips_concurrent_and_repeated_additions() {
    let (db, server, tmdb) = setup().await;
    for (id, body) in [
        (
            "tt1234567",
            json!({"movie_results":[{"id":7,"title":"Orbit","poster_path":"//bad"}],"tv_results":[]}),
        ),
        (
            "tt7654321",
            json!({"movie_results":[],"tv_results":[{"id":7,"name":"Atlas"}]}),
        ),
        (
            "tt0000002",
            json!({"movie_results":[],"tv_results":[{"id":1,"name":"A"},{"id":2,"name":"B"}]}),
        ),
    ] {
        Mock::given(path(format!("/find/{id}")))
            .and(query_param("external_source", "imdb_id"))
            .and(header("authorization", "Bearer fixture"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
    }
    let report = import(&db, "a", Some(&tmdb), request(EXPORT, false))
        .await
        .unwrap();
    assert_eq!(report.added, 0);
    assert_eq!(report.rows[0].title, "Orbit");
    assert_eq!(report.rows[0].tmdb_id, Some(7));
    assert_eq!(report.rows[0].state, State::Ready);
    assert_eq!(report.rows[1].state, State::Duplicate);
    assert_eq!(report.rows[2].state, State::Ready);
    assert_eq!(report.rows[3].state, State::Unsupported);
    assert_eq!(report.rows[4].state, State::Unmatched);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM watchlist_entries")
            .fetch_one(&db)
            .await
            .unwrap(),
        0
    );
    assert!(
        !sqlx::query_scalar::<_, String>("SELECT selection FROM imdb_previews")
            .fetch_one(&db)
            .await
            .unwrap()
            .contains("Private note")
    );
    for (owner, csv) in [("b", EXPORT), ("a", "changed")] {
        assert!(matches!(
            import(&db, owner, None, request(csv, true)).await,
            Err(WatchlistError::Conflict(_))
        ));
    }
    sqlx::query(
        "INSERT INTO watchlist_entries(id,owner_id,kind,title,tmdb_id,date_added,status)
         VALUES ('1','a','series','Custom name',7,'2025-01-01','watching'),('2','b','movie','Other',7,'2025-01-01','planned')",
    ).execute(&db).await.unwrap();
    let report = import(&db, "a", None, request(EXPORT, true)).await.unwrap();
    assert_eq!(report.added, 1);
    assert_eq!(report.rows[0].state, State::Added);
    assert_eq!(report.rows[2].state, State::Duplicate);
    assert_eq!(
        import(&db, "a", None, request(EXPORT, true))
            .await
            .unwrap()
            .added,
        0
    );
    let entries: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT title,status,poster_path FROM watchlist_entries WHERE owner_id='a' ORDER BY title",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        entries,
        vec![
            ("Custom name".into(), "watching".into(), None),
            ("Orbit".into(), "planned".into(), None)
        ]
    );
    sqlx::query("DELETE FROM watchlist_entries WHERE owner_id='a' AND kind='movie'")
        .execute(&db)
        .await
        .unwrap();
    let replay = import(&db, "a", None, request(EXPORT, true)).await.unwrap();
    assert_eq!(replay.added, 0);
    assert_eq!(replay.rows[0].state, State::Duplicate);
    sqlx::query("UPDATE imdb_previews SET expires_at=0")
        .execute(&db)
        .await
        .unwrap();
    assert!(matches!(
        import(&db, "a", None, request(EXPORT, true)).await,
        Err(WatchlistError::Conflict(_))
    ));
}

#[tokio::test]
async fn provider_failure_does_not_authorize_an_import() {
    let (db, server, tmdb) = setup().await;
    let csv = "Const,Title,Title Type\ntt1234567,Orbit,Movie";
    Mock::given(path("/find/tt1234567"))
        .respond_with(ResponseTemplate::new(429).set_body_string("private"))
        .expect(1)
        .mount(&server)
        .await;
    assert!(matches!(
        import(&db, "a", Some(&tmdb), request(csv, false)).await,
        Err(WatchlistError::ProviderUnavailable)
    ));
    assert!(matches!(
        import(&db, "a", None, request(csv, true)).await,
        Err(WatchlistError::Conflict(_))
    ));
}

#[test]
fn rejects_bad_identifiers_headers_and_excess_rows() {
    for input in [
        "Const,Title,Title Type\n../bad,Orbit,Movie",
        "Name\nOrbit",
        "Const,Title,Title Type",
    ] {
        assert!(parse(input).is_err());
    }
    assert!(
        parse(&format!(
            "Const,Title,Title Type\n{}",
            "tt1234567,Orbit,Movie\n".repeat(501)
        ))
        .is_err()
    );
}
