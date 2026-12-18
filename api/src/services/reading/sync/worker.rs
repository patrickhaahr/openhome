use std::time::Duration;

use sqlx::SqlitePool;

use super::super::providers::{Failure, Providers, Target};
use super::{DELIVERY, SERVICES, reconcile};

#[derive(sqlx::FromRow)]
pub(super) struct Job {
    pub owner_id: String,
    pub provider: String,
    pub generation: String,
}

pub fn start(db: SqlitePool, providers: Providers) {
    tokio::spawn(async move {
        futures_util::future::join_all(SERVICES.map(|provider| run(&db, &providers, provider)))
            .await;
    });
}

async fn run(db: &SqlitePool, providers: &Providers, provider: &str) {
    while !db.is_closed() {
        if poll(db, providers, provider).await.is_err() {
            tracing::warn!(provider, "Reading sync could not save its state");
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

pub(super) async fn poll(
    db: &SqlitePool,
    providers: &Providers,
    provider: &str,
) -> sqlx::Result<()> {
    let Some(job) = sqlx::query_as::<_, Job>(
        "SELECT owner_id, provider, generation FROM reading_connections c
         WHERE provider = ? AND state <> 'reauthorize' AND next_at <= unixepoch()
         AND NOT EXISTS (SELECT 1 FROM reading_provider_limits l
                         WHERE l.provider = c.provider AND l.retry_at > unixepoch())
         ORDER BY next_at, rowid LIMIT 1",
    )
    .bind(provider)
    .fetch_optional(db)
    .await?
    else {
        return Ok(());
    };
    let providers = providers.for_services(db, &job.owner_id, &[provider]).await;
    if sqlx::query("SELECT 1 FROM reading_connections WHERE generation=?")
        .bind(&job.generation)
        .fetch_optional(db)
        .await?
        .is_none()
    {
        return Ok(());
    }
    let outcome = sync(db, &providers, &job).await;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    match &outcome {
        Ok(Ok(())) => {
            sqlx::query(
                "UPDATE reading_connections SET state = 'connected', failures = 0,
                 next_at = unixepoch() + ?, last_synced_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE generation = ?",
            )
            .bind(providers.interval())
            .bind(&job.generation)
            .execute(&mut *tx)
            .await?;
        }
        Ok(Err(Failure::Auth | Failure::Permission)) => {
            sqlx::query(
                "UPDATE reading_connections SET state = 'reauthorize' WHERE generation = ?",
            )
            .bind(&job.generation)
            .execute(&mut *tx)
            .await?;
        }
        Ok(Err(_)) | Err(_) => {
            if let Ok(Err(Failure::Retry(seconds))) = &outcome {
                sqlx::query(
                    "INSERT INTO reading_provider_limits(provider, retry_at) VALUES (?, unixepoch() + ?)
                     ON CONFLICT(provider) DO UPDATE SET retry_at = max(retry_at, excluded.retry_at)",
                )
                .bind(provider)
                .bind(i64::try_from(*seconds).unwrap_or(i64::MAX))
                .execute(&mut *tx)
                .await?;
            }
            sqlx::query(
                "UPDATE reading_connections SET state = 'retrying', failures = failures + 1,
                 next_at = unixepoch() + min(3600, 30 << min(failures, 7)) WHERE generation = ?",
            )
            .bind(&job.generation)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    outcome.map(|_| ())
}

async fn sync(
    db: &SqlitePool,
    providers: &Providers,
    job: &Job,
) -> sqlx::Result<Result<(), Failure>> {
    let library = match providers.pull(&job.owner_id, &job.provider).await {
        Ok(library) => library,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(account) = library.account.parse::<i64>() else {
        return Ok(Err(Failure::Auth));
    };
    let Some(pushes) = reconcile::merge(db, job, library).await? else {
        return Ok(Err(Failure::Auth));
    };
    let mut outcome = Ok(());
    for push in pushes {
        match &push.target {
            Target::Update(remote) => {
                let current = match providers
                    .current(&job.owner_id, &job.provider, account, remote)
                    .await
                {
                    Ok(Some(entry)) => entry,
                    Ok(None) => continue,
                    Err(error) => return Ok(Err(error)),
                };
                if current != *remote {
                    let mut connection = db.acquire().await?;
                    reconcile::conflict(
                        &mut connection,
                        &push.id,
                        push.revision,
                        &current,
                        &job.generation,
                    )
                    .await?;
                    continue;
                }
            }
            Target::Create { media_id, .. } => {
                match providers
                    .absent(&job.owner_id, &job.provider, account, *media_id)
                    .await
                {
                    Ok(true) => (),
                    Ok(false) => {
                        sqlx::query(
                            "UPDATE reading_sync_points SET status = 'excluded'
                            WHERE entry_id = ? AND status = 'pending'
                            AND EXISTS (SELECT 1 FROM reading_connections WHERE generation = ?)",
                        )
                        .bind(&push.id)
                        .bind(&job.generation)
                        .execute(db)
                        .await?;
                        continue;
                    }
                    Err(error) => return Ok(Err(error)),
                }
            }
        }
        let _delivery = DELIVERY.lock().await;
        let pending = sqlx::query(
            "UPDATE reading_sync_points SET sending_status = ?, sending_progress = ?
             WHERE entry_id = ? AND EXISTS (
                 SELECT 1 FROM reading_entries e JOIN reading_connections c
                    ON c.owner_id = e.owner_id AND c.provider = e.source
                 WHERE e.id = reading_sync_points.entry_id AND e.revision = ? AND c.generation = ?
             )",
        )
        .bind(&push.status)
        .bind(push.progress)
        .bind(&push.id)
        .bind(push.revision)
        .bind(&job.generation)
        .execute(db)
        .await?;
        if pending.rows_affected() == 0 {
            continue;
        }
        if let Err(failure) = providers
            .push(
                &job.owner_id,
                &job.provider,
                &push.target,
                &push.status,
                push.progress,
            )
            .await
        {
            if failure == Failure::Invalid {
                if let Target::Update(remote) = &push.target {
                    let mut connection = db.acquire().await?;
                    reconcile::conflict(
                        &mut connection,
                        &push.id,
                        push.revision,
                        remote,
                        &job.generation,
                    )
                    .await?;
                } else {
                    outcome = Err(failure);
                }
                continue;
            }
            return Ok(Err(failure));
        }
        let mut connection = db.acquire().await?;
        reconcile::acknowledge(&mut connection, &push.id, &push.status, push.progress).await?;
    }
    Ok(outcome)
}
