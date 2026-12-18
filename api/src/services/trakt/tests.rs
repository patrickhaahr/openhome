use super::{
    merge::merge,
    worker::{Job, deliver, finish},
    *,
};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

async fn setup() -> (SqlitePool, Job) {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    sqlx::raw_sql("INSERT INTO household_users VALUES('a','Alex'),('b','Robin');
        INSERT INTO trakt_connections(owner_id,account,generation,state) VALUES('a','viewer','active','connected');")
        .execute(&db).await.unwrap();
    (
        db,
        Job {
            owner_id: "a".into(),
            account: "viewer".into(),
            generation: "active".into(),
        },
    )
}

fn title(kind: MediaKind) -> Remote {
    Remote {
        title: "Film".into(),
        kind,
        tmdb: 13,
        planned: true,
        completed: false,
        episodes: vec![],
        watched_at: None,
    }
}

async fn conflict(db: &SqlitePool) -> bool {
    sqlx::query_scalar("SELECT conflict_id IS NOT NULL FROM trakt_points")
        .fetch_one(db)
        .await
        .unwrap()
}

#[tokio::test]
async fn disjoint_episode_watches_union_and_series_completion_never_invents_episodes() {
    let (db, job) = setup().await;
    let mut show = title(MediaKind::Series);
    let first = Episode {
        season: 1,
        episode: 1,
    };
    let second = Episode {
        season: 1,
        episode: 2,
    };
    assert!(
        merge(&db, &job, vec![show.clone()])
            .await
            .unwrap()
            .is_empty()
    );
    sqlx::raw_sql("INSERT INTO watchlist_episodes(entry_id,season,episode) SELECT id,1,2 FROM watchlist_entries;
        UPDATE watchlist_entries SET status='completed',completion_date=date_added;").execute(&db).await.unwrap();
    show.planned = false;
    show.episodes.push(first);
    let changes = merge(&db, &job, vec![show.clone()]).await.unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].action, Action::Episode(second));
    show.episodes.push(second);
    assert!(
        merge(&db, &job, vec![show.clone()])
            .await
            .unwrap()
            .is_empty()
    );
    let watches = sqlx::query_as::<_, Episode>(
        "SELECT season,episode FROM watchlist_episodes ORDER BY episode",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(watches, vec![first, second]);
    show.episodes.pop();
    assert!(merge(&db, &job, vec![show]).await.unwrap().is_empty());
    assert!(conflict(&db).await);
}

#[tokio::test]
async fn removed_plan_is_paused_until_owner_accepts_or_resends_and_local_deletion_does_not_resurrect()
 {
    let (db, job) = setup().await;
    let movie = title(MediaKind::Movie);
    merge(&db, &job, vec![movie.clone()]).await.unwrap();
    assert!(merge(&db, &job, vec![]).await.unwrap().is_empty());
    assert!(conflict(&db).await);
    sqlx::query("UPDATE trakt_points SET resolution='remote'")
        .execute(&db)
        .await
        .unwrap();
    for _ in 0..2 {
        assert!(merge(&db, &job, vec![]).await.unwrap().is_empty());
        assert!(!conflict(&db).await);
    }
    merge(&db, &job, vec![movie.clone()]).await.unwrap();
    merge(&db, &job, vec![]).await.unwrap();
    sqlx::query("UPDATE trakt_points SET resolution='local'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        merge(&db, &job, vec![]).await.unwrap()[0].action,
        Action::Plan
    );
    sqlx::query("DELETE FROM watchlist_entries")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        merge(&db, &job, vec![movie]).await.unwrap()[0].action,
        Action::Unplan
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM watchlist_entries")
            .fetch_one(&db)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn uncertain_history_delivery_is_never_blindly_replayed() {
    let (db, job) = setup().await;
    let server = MockServer::start().await;
    let client = Client::new(
        &Providers::fixture(&server.uri()),
        "demo".into(),
        "demo".into(),
    )
    .unwrap();
    unwatched(&server, 13).await;
    Mock::given(method("POST"))
        .and(path("/trakt/sync/history"))
        .respond_with(ResponseTemplate::new(502))
        .expect(1)
        .mount(&server)
        .await;
    let mut movie = title(MediaKind::Movie);
    merge(&db, &job, vec![movie.clone()]).await.unwrap();
    sqlx::query("UPDATE watchlist_entries SET status='completed',completion_date=date_added")
        .execute(&db)
        .await
        .unwrap();
    let changes = merge(&db, &job, vec![movie.clone()]).await.unwrap();
    assert_eq!(changes[0].action, Action::Movie);
    deliver(&db, &job, &client, changes).await.unwrap().unwrap();
    assert!(
        merge(&db, &job, vec![movie.clone()])
            .await
            .unwrap()
            .is_empty()
    );
    assert!(conflict(&db).await);
    movie.planned = false;
    movie.completed = true;
    assert!(merge(&db, &job, vec![movie]).await.unwrap().is_empty());
}

#[tokio::test]
async fn disconnect_fences_in_flight_work_without_resetting_provider_limits_or_history() {
    let (db, job) = setup().await;
    let mut movie = title(MediaKind::Movie);
    movie.completed = true;
    movie.planned = false;
    merge(&db, &job, vec![movie]).await.unwrap();
    finish(&db, &job, 1, Err(Failure::Retry(600)))
        .await
        .unwrap();
    manage(&db, "a", &Providers::default(), "disconnect")
        .await
        .unwrap();
    assert!(
        merge(&db, &job, vec![title(MediaKind::Series)])
            .await
            .unwrap()
            .is_empty()
    );
    finish(&db, &job, 1, Ok(())).await.unwrap();
    let (state,limited,status):(String,bool,String)=sqlx::query_as("SELECT state,retry_at>unixepoch()+500,status FROM trakt_connections,trakt_limit,watchlist_entries").fetch_one(&db).await.unwrap();
    assert_eq!(state, "disconnected");
    assert!(limited);
    assert_eq!(status, "completed");
    activate(&db, "a", "other").await.unwrap();
    let replacement = sqlx::query_as::<_, Job>("SELECT * FROM trakt_connections")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(merge(&db, &replacement, vec![]).await.unwrap().is_empty());
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT conflict_id IS NOT NULL FROM trakt_points WHERE account='other'"
        )
        .fetch_one(&db)
        .await
        .unwrap()
    );
}

async fn unwatched(server: &MockServer, tmdb: i64) {
    Mock::given(method("GET"))
        .and(path(format!("/trakt/search/tmdb/{tmdb}")))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!([{"type":"movie","movie":{"ids":{"trakt":tmdb,"tmdb":tmdb}}}]),
            ),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/trakt/sync/history/movies/{tmdb}")))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Pagination-Page", "1")
                .insert_header("X-Pagination-Page-Count", "1")
                .insert_header("X-Pagination-Item-Count", "0")
                .set_body_json(json!([])),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn plan_cap_defers_only_plans_and_never_opens_per_title_conflicts() {
    let (db, job) = setup().await;
    let server = MockServer::start().await;
    let client = Client::new(
        &Providers::fixture(&server.uri()),
        "demo".into(),
        "demo".into(),
    )
    .unwrap();
    unwatched(&server, 2).await;
    unwatched(&server, 3).await;
    Mock::given(method("POST"))
        .and(path("/trakt/sync/watchlist"))
        .respond_with(ResponseTemplate::new(420))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/trakt/sync/history"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"added":{"movies":1}})))
        .expect(2)
        .mount(&server)
        .await;
    sqlx::raw_sql("INSERT INTO watchlist_entries(id,owner_id,kind,title,date_added,tmdb_id,status,completion_date) VALUES
        ('a','a','movie','Plan','2026-01-01',1,'planned',NULL),
        ('b','a','movie','Film','2026-01-01',2,'completed','2026-01-02'),
        ('c','a','movie','Other','2026-01-01',3,'planned',NULL);").execute(&db).await.unwrap();
    let changes = merge(&db, &job, vec![]).await.unwrap();
    let outcome = deliver(&db, &job, &client, changes).await.unwrap();
    assert_eq!(outcome, Err(Failure::Limit));
    finish(&db, &job, 900, outcome).await.unwrap();
    sqlx::query(
        "UPDATE watchlist_entries SET status='completed',completion_date=date_added WHERE id='c'",
    )
    .execute(&db)
    .await
    .unwrap();
    let mut movie = title(MediaKind::Movie);
    movie.tmdb = 2;
    movie.planned = false;
    movie.completed = true;
    let changes = merge(&db, &job, vec![movie]).await.unwrap();
    assert_eq!(
        deliver(&db, &job, &client, changes).await.unwrap(),
        Err(Failure::Limit)
    );
    let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM trakt_points WHERE conflict IS NOT NULL OR pending IS NOT NULL)")
        .fetch_one(&db).await.unwrap();
    assert!(!blocked);
    let code: String =
        sqlx::query_scalar("SELECT error FROM trakt_connections WHERE plan_retry_at>unixepoch()")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(code, "plan_limit");
    finish(&db, &job, 900, Err(Failure::Invalid)).await.unwrap();
    let code: String = sqlx::query_scalar("SELECT error FROM trakt_connections")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(code, "invalid_snapshot");
}

#[tokio::test]
async fn specials_stay_local_without_a_remote_read_baseline() {
    let (db, job) = setup().await;
    sqlx::raw_sql(
        "INSERT INTO watchlist_entries(id,owner_id,kind,title,date_added,tmdb_id,status)
        VALUES('specials','a','series','Series','2026-01-01',1,'watching');
        INSERT INTO watchlist_episodes(entry_id,season,episode) VALUES('specials',0,1);",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(merge(&db, &job, vec![]).await.unwrap().is_empty());
}

#[tokio::test]
async fn unknown_tmdb_history_does_not_block_another_movie() {
    let (db, job) = setup().await;
    let server = MockServer::start().await;
    let client = Client::new(
        &Providers::fixture(&server.uri()),
        "demo".into(),
        "demo".into(),
    )
    .unwrap();
    Mock::given(method("GET"))
        .and(path("/trakt/search/tmdb/1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;
    unwatched(&server, 2).await;
    Mock::given(method("POST"))
        .and(path("/trakt/sync/history"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"added":{"movies":1}})))
        .expect(1)
        .mount(&server)
        .await;
    sqlx::raw_sql("INSERT INTO watchlist_entries(id,owner_id,kind,title,date_added,tmdb_id,status,completion_date) VALUES
        ('a','a','movie','Unknown','2026-01-01',1,'completed','2026-01-02'),
        ('b','a','movie','Film','2026-01-01',2,'completed','2026-01-02');").execute(&db).await.unwrap();
    let changes = merge(&db, &job, vec![]).await.unwrap();
    let outcome = deliver(&db, &job, &client, changes).await.unwrap();
    assert_eq!(outcome, Ok(()));
    finish(&db, &job, 900, outcome).await.unwrap();
    let conflict: (String, i64, bool) = sqlx::query_as(
        "SELECT c.state, c.attempts, p.conflict_id IS NOT NULL
         FROM trakt_connections c JOIN trakt_points p USING(owner_id,account)
         WHERE p.entry_id='a'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(conflict, ("conflict".to_owned(), 0, true));
    let mut watched = title(MediaKind::Movie);
    watched.tmdb = 2;
    watched.planned = false;
    watched.completed = true;
    assert!(merge(&db, &job, vec![watched]).await.unwrap().is_empty());
    server.verify().await;
}
