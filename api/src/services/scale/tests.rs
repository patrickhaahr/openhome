use super::*;

const RANGE: std::ops::RangeInclusive<u32> = 80_000..=90_000;

async fn database() -> sqlx::SqlitePool {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    db
}

fn now() -> chrono::DateTime<chrono::Utc> {
    "2026-07-12T12:00:00Z".parse().unwrap()
}

fn sample(time: &str, grams: u32) -> [u8; 22] {
    let instant: chrono::DateTime<chrono::Utc> = time.parse().unwrap();
    let seconds = u32::try_from(instant.timestamp()).unwrap();
    let mut data = [0x35; 22];
    data[..4].copy_from_slice(&seconds.to_be_bytes());
    data[4..6].copy_from_slice(&u16::try_from(grams / 50).unwrap().to_be_bytes());
    data
}

#[tokio::test]
async fn local_midnight_splits_samples_and_accepts_timestamp_flag() {
    let db = database().await;
    let mut first = sample("2026-07-10T21:59:59Z", 80_000);
    first[0] |= 0x80;
    let second = sample("2026-07-10T22:00:00Z", 90_000);
    let samples = [second, first, second];
    assert_eq!(import(&db, &samples, RANGE, now()).await.unwrap(), 2);
    assert_eq!(import(&db, &samples, RANGE, now()).await.unwrap(), 0);

    let rows = sqlx::query_as::<_, (String, f64, i64, Vec<u8>)>(
        "SELECT date, weight_kg, bf700_measured_at, bf700_sample FROM body_weight ORDER BY date",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let midnight = "2026-07-10T22:00:00Z"
        .parse::<chrono::DateTime<chrono::Utc>>()
        .unwrap()
        .timestamp();
    assert_eq!(
        rows,
        vec![
            ("2026-07-10".into(), 80.0, midnight - 1, first.to_vec()),
            ("2026-07-11".into(), 90.0, midnight, second.to_vec()),
        ]
    );
}

#[tokio::test]
async fn newer_scale_sample_replaces_only_the_same_days_scale_reading() {
    let db = database().await;
    sqlx::query("INSERT INTO body_weight (date, weight_kg) VALUES ('2026-07-10', 84.5)")
        .execute(&db)
        .await
        .unwrap();
    let manual_day = sample("2026-07-10T15:00:00Z", 82_000);
    let early = sample("2026-07-11T04:30:00Z", 83_000);
    let late = sample("2026-07-11T15:10:00Z", 83_250);
    assert_eq!(import(&db, &[early], RANGE, now()).await.unwrap(), 1);
    let history = [late, early, manual_day];
    assert_eq!(import(&db, &history, RANGE, now()).await.unwrap(), 1);
    assert_eq!(import(&db, &[early], RANGE, now()).await.unwrap(), 0);

    let rows = sqlx::query_as::<_, (f64, Option<i64>, Option<Vec<u8>>)>(
        "SELECT weight_kg, bf700_measured_at, bf700_sample FROM body_weight ORDER BY date",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let stamp = "2026-07-11T15:10:00Z"
        .parse::<chrono::DateTime<chrono::Utc>>()
        .unwrap()
        .timestamp();
    assert_eq!(
        rows,
        vec![
            (84.5, None, None),
            (83.25, Some(stamp), Some(late.to_vec()))
        ]
    );
}

#[tokio::test]
async fn rejects_invalid_weights_and_bad_timestamps_without_discarding_a_valid_reading() {
    let db = database().await;
    let accepted = sample("2026-07-12T12:00:00Z", 81_150);
    let samples = [
        sample("1999-12-31T23:59:59Z", 88_000),
        sample("2026-07-10T13:00:00Z", 0),
        sample("2026-07-11T13:00:00Z", 180_050),
        accepted,
        sample("2026-07-12T12:00:01Z", 85_000),
    ];
    assert_eq!(import(&db, &samples, RANGE, now()).await.unwrap(), 1);
    let stored = sqlx::query_scalar::<_, Vec<u8>>("SELECT bf700_sample FROM body_weight")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(stored, vec![accepted.to_vec()]);
}

#[tokio::test]
async fn backup_includes_skipped_samples_and_rolls_back_with_failed_import() {
    let db = database().await;
    let readings = [
        sample("2026-07-10T12:00:00Z", 85_000),
        sample("2026-07-11T12:00:00Z", 0),
    ];
    sqlx::query("CREATE TRIGGER reject_sample BEFORE INSERT ON body_weight BEGIN SELECT RAISE(FAIL,'locked'); END")
        .execute(&db).await.unwrap();
    assert!(import(&db, &readings, RANGE, now()).await.is_err());
    let backups = || sqlx::query_scalar::<_, Vec<u8>>("SELECT payload FROM bf700_transfers");
    assert_eq!(backups().fetch_all(&db).await.unwrap(), [] as [Vec<u8>; 0]);
    sqlx::query("DROP TRIGGER reject_sample")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(import(&db, &readings, RANGE, now()).await.unwrap(), 1);
    assert_eq!(import(&db, &readings, RANGE, now()).await.unwrap(), 0);
    assert_eq!(
        backups().fetch_all(&db).await.unwrap(),
        vec![readings.concat()]
    );
}

#[tokio::test]
async fn a_silently_ignored_daily_insert_cannot_authorize_clearance() {
    let db = database().await;
    sqlx::query(
        "CREATE TRIGGER skip_sample BEFORE INSERT ON body_weight BEGIN SELECT RAISE(IGNORE); END",
    )
    .execute(&db)
    .await
    .unwrap();
    let readings = [sample("2026-07-10T12:00:00Z", 85_000)];
    assert!(import(&db, &readings, RANGE, now()).await.is_err());
}

#[tokio::test]
async fn scale_sync_accepts_large_weight_changes_and_stores_all_metrics() {
    let db = database().await;
    let mut reading = sample("2026-07-10T12:00:00Z", 50_000);
    for (bytes, value) in reading[6..]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip([512u16, 220, 570, 410, 56, 1410, 2240, 201])
    {
        bytes.copy_from_slice(&value.to_be_bytes());
    }
    let second = sample("2026-07-11T12:00:00Z", 121_000);
    assert_eq!(
        import(&db, &[reading, second], 50_000..=121_000, now())
            .await
            .unwrap(),
        2
    );
    let stored: String =
        sqlx::query_scalar("SELECT bf700_composition FROM body_weight ORDER BY date LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stored).unwrap(),
        serde_json::json!({
            "measured_at":"2026-07-10T12:00:00Z","impedance_ohm":512,"body_fat_pct":22.0,
            "body_water_pct":57.0,"muscle_pct":41.0,"bone_mass_kg":2.8,
            "bmr_kcal_per_day":1410,"amr_kcal_per_day":2240,"bmi":20.1,
            "body_fat_kg":11.0,"body_water_kg":28.5,"muscle_kg":20.5
        })
    );
}

#[tokio::test]
async fn profile_range_includes_endpoints_and_archives_the_nearest_outliers() {
    let db = database().await;
    let scale = Scale::parse(r#"["00:00:00:00:00:01","0011223344556677",60000,80000]"#).unwrap();
    let samples = [
        sample("2026-07-08T12:00:00Z", 59_950),
        sample("2026-07-09T12:00:00Z", 60_000),
        sample("2026-07-10T12:00:00Z", 80_000),
        sample("2026-07-11T12:00:00Z", 80_050),
    ];
    assert_eq!(import(&db, &samples, scale.range, now()).await.unwrap(), 2);
    let weights = sqlx::query_scalar::<_, f64>("SELECT weight_kg FROM body_weight ORDER BY date")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(weights, vec![60.0, 80.0]);
    let archived = sqlx::query_scalar::<_, Vec<u8>>("SELECT payload FROM bf700_transfers")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(archived, samples.as_flattened());
}
