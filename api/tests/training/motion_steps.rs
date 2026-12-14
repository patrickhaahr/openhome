use super::context_support::{IMPORTED, SOURCE, context_ok, daily, day, mirror};
use super::mirror::test_app_with_noop_db;
use openhome_api::services::training::{recovery_day, step_estimates};
use serde_json::json;

#[tokio::test]
async fn gravity_backfill_respects_reported_zero_and_late_corrections() {
    let date = "2026-10-25";
    let next = "2026-10-26";
    let accepted = "2026-10-27T00:00:00Z";
    let mirror = mirror(
        date,
        "2026-10-27",
        &[daily(next, json!({"steps":0}))],
        &[],
        &[],
        accepted,
    )
    .await;
    let db = &mirror.db;
    let start = day(date).start().timestamp();
    let end = day(next).end().timestamp();
    sqlx::query(
        "WITH RECURSIVE times(t) AS (SELECT ? UNION ALL SELECT t+1 FROM times WHERE t+1 < ?)
        INSERT INTO gravity_sample(source_id,device_id,ts,x,y,z)
        SELECT ?,?,t,t%2,0,0 FROM times",
    )
    .bind(start)
    .bind(end)
    .bind(SOURCE)
    .bind(IMPORTED)
    .execute(db)
    .await
    .unwrap();
    let app = test_app_with_noop_db(db.clone()).await;
    let before = context_ok(&app, date, next).await;
    assert!(before["days"][0]["steps"]["value"].is_null());
    let mut estimator = step_estimates::Estimator::new(0.1).unwrap();
    assert_eq!(estimator.refresh(db).await.unwrap(), 2);
    assert_eq!(estimator.refresh(db).await.unwrap(), 0);
    let body = context_ok(&app, date, next).await;
    let estimate = json!({"value":9000,"unit":"count","source":"openhome-motion-estimate"});
    assert_eq!(body["days"][0]["steps"], estimate);
    assert_eq!(
        body["days"][1]["steps"],
        json!({"value":0,"unit":"count","source":IMPORTED})
    );
    assert_eq!(
        serde_json::to_value(recovery_day(db, day(date)).await.unwrap()).unwrap()["steps"],
        estimate
    );
    let records: Vec<_> = (0..20)
        .map(|offset| {
            json!({"type":"record","key":{"ts":start+offset},
        "data":{"x":0,"y":0,"z":0,"dynAccel":null}})
        })
        .collect();
    let header = json!({"type":"batch","protocolVersion":"1.0","batchId":uuid::Uuid::new_v4(),
        "sourceId":SOURCE,"deviceId":IMPORTED,"stream":"gravitySample","delivery":"append",
        "recordCount":records.len(),"startCursor":null,"endCursor":{"rowId":20,"keySha256":"0".repeat(64)}});
    mirror.send(&header, &records, accepted).await;
    assert_eq!(estimator.refresh(db).await.unwrap(), 1);
    let after = context_ok(&app, date, next).await;
    assert_eq!(after["days"][0]["steps"]["value"], 8998);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM daily_metric")
            .fetch_one(db)
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn incomplete_motion_and_other_straps_do_not_fill_a_missing_day() {
    let date = "2026-03-29";
    let mirror = mirror(date, "2026-03-30", &[], &[], &[], "2026-03-30T00:00:00Z").await;
    let start = day(date).start().timestamp();
    for (device, count) in [(IMPORTED, 60), ("another-strap", 23 * 3600)] {
        sqlx::query(
            "WITH RECURSIVE times(t) AS (SELECT ? UNION ALL SELECT t+1 FROM times WHERE t+1 < ?)
            INSERT INTO gravity_sample(source_id,device_id,ts,x,y,z)
            SELECT ?,?,t,t%2,0,0 FROM times",
        )
        .bind(start)
        .bind(start + count)
        .bind(SOURCE)
        .bind(device)
        .execute(&mirror.db)
        .await
        .unwrap();
    }
    let mut estimator = step_estimates::Estimator::new(0.1).unwrap();
    assert_eq!(estimator.refresh(&mirror.db).await.unwrap(), 1);
    let recovery = mirror.recovery_day(date).await;
    assert_eq!(
        recovery["steps"],
        json!({"value":null,"unit":"count","source":null})
    );
    step_estimates::start(mirror.db.clone(), None)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM step_estimate")
            .fetch_one(&mirror.db)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn only_confirmed_history_supplies_missing_past_steps() {
    let date = "2026-10-25";
    let next = "2026-10-26";
    let mirror = mirror(
        date,
        "2026-10-27",
        &[daily(next, json!({"steps":0}))],
        &[],
        &[],
        "2026-10-27T00:00:00Z",
    )
    .await;
    let db = &mirror.db;
    sqlx::query("INSERT INTO step_estimate(source_id,day,steps,valid_until,coefficient) VALUES
        ('unrelated',?,9999,NULL,0.1),('previous',?,2345,NULL,0.1),('previous',?,3456,NULL,0.1),(?,?,123,1,0.1)")
        .bind(date).bind(date).bind(next).bind(SOURCE).bind(date).execute(db).await.unwrap();
    let app = test_app_with_noop_db(db.clone()).await;
    assert!(context_ok(&app, date, next).await["days"][0]["steps"]["value"].is_null());
    sqlx::query(
        "INSERT INTO step_history(receiver_state_id,source_id,previous_source_id)
        SELECT receiver_state_id,?,'previous' FROM receiver_state",
    )
    .bind(SOURCE)
    .execute(db)
    .await
    .unwrap();
    let body = context_ok(&app, date, next).await;
    assert_eq!(
        body["days"][0]["steps"],
        json!({"value":2345,"unit":"count","source":"openhome-motion-estimate"})
    );
    assert_eq!(body["days"][1]["steps"]["value"], 0);
    sqlx::query("UPDATE step_estimate SET valid_until=NULL WHERE source_id=?")
        .bind(SOURCE)
        .execute(db)
        .await
        .unwrap();
    assert_eq!(
        context_ok(&app, date, next).await["days"][0]["steps"]["value"],
        123
    );
    sqlx::query("DELETE FROM step_estimate WHERE source_id=?")
        .bind(SOURCE)
        .execute(db)
        .await
        .unwrap();
    sqlx::query("UPDATE step_history SET receiver_state_id='retired'")
        .execute(db)
        .await
        .unwrap();
    assert!(context_ok(&app, date, next).await["days"][0]["steps"]["value"].is_null());
}
