use std::time::Duration;

use sqlx::{SqlitePool, types::Json};
use uuid::Uuid;

use super::{
    Action, Client, DELIVERY, Failure, Providers, client, limited,
    merge::{self, Push},
    reconcile::Snapshot,
};

#[derive(sqlx::FromRow)]
pub(super) struct Job {
    pub owner_id: String,
    pub generation: String,
    pub account: String,
}

pub fn start(db: SqlitePool, providers: Providers) {
    tokio::spawn(async move {
        while !db.is_closed() {
            if poll(&db, &providers).await.is_err() {
                tracing::warn!("Trakt sync could not save its state");
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

async fn poll(db: &SqlitePool, providers: &Providers) -> sqlx::Result<()> {
    let Some(job) = sqlx::query_as::<_, Job>(
        "SELECT owner_id,generation,account FROM trakt_connections
         WHERE state NOT IN ('disconnected','reauthorize') AND next_at<=unixepoch()
         AND NOT EXISTS(SELECT 1 FROM trakt_limit WHERE retry_at>unixepoch())
         ORDER BY next_at,rowid LIMIT 1",
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(());
    };
    let outcome = run(db, providers, &job).await;
    finish(
        db,
        &job,
        providers.interval(),
        match &outcome {
            Ok(result) => *result,
            Err(_) => Err(Failure::Retry(0)),
        },
    )
    .await?;
    outcome.map(|_| ())
}

pub(super) async fn finish(
    db: &SqlitePool,
    job: &Job,
    interval: i64,
    outcome: Result<(), Failure>,
) -> sqlx::Result<()> {
    match outcome {
        Ok(()) => {
            sqlx::query("UPDATE trakt_connections SET
                state=CASE WHEN EXISTS(SELECT 1 FROM trakt_points p
                    WHERE p.owner_id=trakt_connections.owner_id AND p.account=trakt_connections.account
                    AND p.conflict IS NOT NULL AND p.resolution IS NULL) THEN 'conflict' ELSE 'connected' END,
                attempts=0,next_at=unixepoch()+?,last_success=strftime('%Y-%m-%dT%H:%M:%fZ','now'),error=NULL
                WHERE generation=?")
                .bind(interval).bind(&job.generation).execute(db).await?;
        }
        Err(Failure::Auth) => {
            sqlx::query("UPDATE trakt_connections SET state='reauthorize',error='Reconnect Trakt' WHERE generation=?")
                .bind(&job.generation).execute(db).await?;
        }
        Err(Failure::Limit) => {
            sqlx::query("UPDATE trakt_connections SET state='retrying',error='plan_limit',
                next_at=unixepoch()+?,attempts=0,
                plan_retry_at=CASE WHEN plan_retry_at>unixepoch() THEN plan_retry_at ELSE unixepoch()+3600 END
                WHERE generation=?")
                .bind(interval).bind(&job.generation).execute(db).await?;
        }
        Err(error) => {
            if let Failure::Retry(seconds) = error
                && seconds > 0
            {
                limited(db, seconds).await?;
            }
            let reason = if error == Failure::Invalid {
                "invalid_snapshot"
            } else {
                "unavailable"
            };
            sqlx::query(
                "UPDATE trakt_connections SET state='retrying',attempts=attempts+1,
                next_at=unixepoch()+min(3600,30 << min(attempts,7)),error=?
                WHERE generation=?",
            )
            .bind(reason)
            .bind(&job.generation)
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

async fn run(
    db: &SqlitePool,
    providers: &Providers,
    job: &Job,
) -> sqlx::Result<Result<(), Failure>> {
    let client = {
        let _guard = DELIVERY.lock().await;
        if !active(db, job).await? {
            return Ok(Ok(()));
        }
        match client(db, &job.owner_id, providers).await {
            Ok(client) => client,
            Err(error) => return Ok(Err(error)),
        }
    };
    match client.account().await {
        Ok(account) if account == job.account => (),
        Ok(_) => return Ok(Err(Failure::Auth)),
        Err(error) => return Ok(Err(error)),
    }
    let items = match client.pull().await {
        Ok(items) => items,
        Err(error) => return Ok(Err(error)),
    };
    let pushes = merge::merge(db, job, items).await?;
    deliver(db, job, &client, pushes).await
}

async fn active(db: &SqlitePool, job: &Job) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM trakt_connections WHERE generation=? AND state<>'disconnected')")
        .bind(&job.generation).fetch_one(db).await
}

pub(super) async fn deliver(
    db: &SqlitePool,
    job: &Job,
    client: &Client,
    mut pushes: Vec<Push>,
) -> sqlx::Result<Result<(), Failure>> {
    pushes.sort_by_key(|push| match push.action {
        Action::Movie | Action::Episode(_) => 0,
        Action::Unplan => 1,
        Action::Plan => 2,
    });
    let deferred:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM trakt_connections WHERE generation=? AND plan_retry_at>unixepoch())")
        .bind(&job.generation).fetch_one(db).await?;
    for push in pushes {
        if !active(db, job).await? {
            break;
        }
        let present = match push.action {
            Action::Plan if deferred => return Ok(Err(Failure::Limit)),
            Action::Plan | Action::Unplan => Ok(false),
            Action::Movie | Action::Episode(_) => {
                client.watched(push.kind, push.tmdb, push.action).await
            }
        };
        let _guard = DELIVERY.lock().await;
        if !active(db, job).await? {
            break;
        }
        if push.action == Action::Unplan {
            let removed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM trakt_removed WHERE owner_id=? AND account=? AND kind=? AND tmdb=? AND unplan=1)")
                .bind(&job.owner_id).bind(&job.account).bind(push.kind).bind(push.tmdb).fetch_one(db).await?;
            if !removed {
                continue;
            }
            if let Err(error) = client.push(push.kind, push.tmdb, push.action).await {
                return Ok(Err(error));
            }
            sqlx::query("UPDATE trakt_removed SET unplan=0 WHERE owner_id=? AND account=? AND kind=? AND tmdb=?")
                .bind(&job.owner_id).bind(&job.account).bind(push.kind).bind(push.tmdb).execute(db).await?;
            continue;
        }
        let Some(Json(mut snapshot)) = sqlx::query_scalar::<_, Json<Snapshot>>(
            "UPDATE trakt_points SET pending=? WHERE owner_id=? AND account=? AND entry_id=?
             AND pending IS NULL AND conflict IS NULL AND EXISTS(
                 SELECT 1 FROM watchlist_entries WHERE id=entry_id AND status=? AND tmdb_id=?)
             RETURNING remote",
        )
        .bind(Json(push.action))
        .bind(&job.owner_id)
        .bind(&job.account)
        .bind(&push.id)
        .bind(push.status)
        .bind(push.tmdb)
        .fetch_optional(db)
        .await?
        else {
            continue;
        };
        let result = match present {
            Ok(true) => Ok(()),
            Ok(false) => client.push(push.kind, push.tmdb, push.action).await,
            Err(error) => Err(error),
        };
        match result {
            Ok(()) => {
                snapshot.confirm(push.action);
                sqlx::query(
                    "UPDATE trakt_points SET remote=?,pending=NULL WHERE account=? AND entry_id=?",
                )
                .bind(Json(snapshot))
                .bind(&job.account)
                .bind(&push.id)
                .execute(db)
                .await?;
            }
            Err(Failure::Uncertain) => (),
            Err(Failure::Invalid) => {
                sqlx::query("UPDATE trakt_points SET pending=NULL,conflict='Trakt could not match this title or accept this update.',conflict_id=? WHERE account=? AND entry_id=?")
                    .bind(Uuid::new_v4().to_string()).bind(&job.account).bind(&push.id).execute(db).await?;
            }
            Err(error) => {
                sqlx::query("UPDATE trakt_points SET pending=NULL WHERE account=? AND entry_id=?")
                    .bind(&job.account)
                    .bind(&push.id)
                    .execute(db)
                    .await?;
                return Ok(Err(error));
            }
        }
    }
    Ok(Ok(()))
}
