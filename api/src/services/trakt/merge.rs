use std::collections::{BTreeSet, HashMap};

use sqlx::{SqliteConnection, SqlitePool, types::Json};
use uuid::Uuid;

use super::{
    Action, Episode, MediaKind, Remote, WatchStatus,
    reconcile::{Point, Snapshot, decide},
    worker::Job,
};
use crate::services::watchlist::today;

#[derive(sqlx::FromRow)]
struct Local {
    id: String,
    status: WatchStatus,
    kind: MediaKind,
    tmdb_id: i64,
    other_account: bool,
}

pub(super) struct Push {
    pub id: String,
    pub status: WatchStatus,
    pub kind: MediaKind,
    pub tmdb: i64,
    pub action: Action,
}

pub(super) async fn merge(
    db: &SqlitePool,
    job: &Job,
    items: Vec<Remote>,
) -> sqlx::Result<Vec<Push>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if !sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM trakt_connections WHERE generation=?)",
    )
    .bind(&job.generation)
    .fetch_one(&mut *tx)
    .await?
    {
        return Ok(vec![]);
    }
    let mut pushes = Vec::new();
    let mut remote = HashMap::new();
    let date = today();
    for item in items {
        let removed: Option<bool> = sqlx::query_scalar(
            "SELECT unplan FROM trakt_removed WHERE owner_id=? AND account=? AND kind=? AND tmdb=?",
        )
        .bind(&job.owner_id)
        .bind(&job.account)
        .bind(item.kind)
        .bind(item.tmdb)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(unplan) = removed {
            if unplan && item.planned {
                pushes.push(Push {
                    id: String::new(),
                    status: WatchStatus::Planned,
                    kind: item.kind,
                    tmdb: item.tmdb,
                    action: Action::Unplan,
                });
            }
            continue;
        }
        let added = item
            .watched_at
            .as_deref()
            .map_or(date.as_str(), |value| value.min(date.as_str()));
        sqlx::query("INSERT INTO watchlist_entries(id,owner_id,kind,title,date_added,tmdb_id)
            VALUES(?,?,?,?,?,?) ON CONFLICT(owner_id,kind,tmdb_id) WHERE tmdb_id IS NOT NULL DO NOTHING")
            .bind(Uuid::new_v4().to_string()).bind(&job.owner_id).bind(item.kind)
            .bind(&item.title).bind(added).bind(item.tmdb).execute(&mut *tx).await?;
        remote.insert((item.kind, item.tmdb), item);
    }
    sqlx::query("UPDATE trakt_removed SET unplan=0 WHERE owner_id=? AND account=? AND unplan=1
        AND NOT EXISTS (SELECT 1 FROM json_each(?) j WHERE json_extract(j.value,'$[0]')=kind AND json_extract(j.value,'$[1]')=tmdb)")
        .bind(&job.owner_id).bind(&job.account).bind(Json(pushes.iter().map(|p|(p.kind,p.tmdb)).collect::<Vec<_>>()))
        .execute(&mut *tx).await?;
    let locals = sqlx::query_as::<_, Local>(
        "SELECT id,status,kind,tmdb_id,
        EXISTS(SELECT 1 FROM trakt_points WHERE entry_id=e.id AND account<>?) AS other_account
        FROM watchlist_entries e WHERE owner_id=? AND tmdb_id IS NOT NULL ORDER BY id",
    )
    .bind(&job.account)
    .bind(&job.owner_id)
    .fetch_all(&mut *tx)
    .await?;
    for local in locals {
        let item = remote.get(&(local.kind, local.tmdb_id));
        reconcile(&mut tx, job, &local, item, &mut pushes).await?;
    }
    tx.commit().await?;
    Ok(pushes)
}

async fn reconcile(
    db: &mut SqliteConnection,
    job: &Job,
    local: &Local,
    item: Option<&Remote>,
    pushes: &mut Vec<Push>,
) -> sqlx::Result<()> {
    let point = sqlx::query_as::<_, Point>(
        "SELECT * FROM trakt_points WHERE owner_id=? AND account=? AND entry_id=?",
    )
    .bind(&job.owner_id)
    .bind(&job.account)
    .bind(&local.id)
    .fetch_optional(&mut *db)
    .await?;
    let episodes = sqlx::query_as::<_, Episode>(
        "SELECT season,episode FROM watchlist_episodes WHERE entry_id=?",
    )
    .bind(&local.id)
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .collect::<BTreeSet<_>>();
    let remote = Snapshot::from_remote(item);
    let decision = decide(
        local.kind,
        local.status,
        &episodes,
        &remote,
        point.as_ref(),
        local.other_account,
    );
    for ep in remote.episodes.difference(&episodes) {
        sqlx::query("INSERT INTO watchlist_episodes(entry_id,season,episode) VALUES(?,?,?)")
            .bind(&local.id)
            .bind(ep.season)
            .bind(ep.episode)
            .execute(&mut *db)
            .await?;
    }
    if decision.status != local.status {
        sqlx::query(
            "UPDATE watchlist_entries SET status=?1,
            completion_date=CASE WHEN ?1='completed' THEN max(date_added,?2) END WHERE id=?3",
        )
        .bind(decision.status)
        .bind(
            item.and_then(|m| m.watched_at.clone())
                .unwrap_or_else(today),
        )
        .bind(&local.id)
        .execute(&mut *db)
        .await?;
    }
    let count = i64::try_from(episodes.union(&remote.episodes).count()).unwrap_or(i64::MAX);
    let id = decision.conflict.map(|_| Uuid::new_v4().to_string());
    sqlx::query("INSERT INTO trakt_points(owner_id,account,entry_id,status,episode_count,remote,ignored,conflict,conflict_id)
        VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(owner_id,account,entry_id) DO UPDATE SET
        status=excluded.status,episode_count=excluded.episode_count,remote=excluded.remote,ignored=excluded.ignored,
        pending=NULL,resolution=NULL,
        conflict=CASE WHEN conflict_id IS NOT NULL AND excluded.conflict_id IS NOT NULL
            AND status=excluded.status AND remote=excluded.remote AND episode_count=excluded.episode_count
            THEN conflict ELSE excluded.conflict END,
        conflict_id=CASE WHEN conflict_id IS NOT NULL AND excluded.conflict_id IS NOT NULL
            AND status=excluded.status AND remote=excluded.remote AND episode_count=excluded.episode_count
            THEN conflict_id ELSE excluded.conflict_id END")
        .bind(&job.owner_id).bind(&job.account).bind(&local.id).bind(decision.status).bind(count)
        .bind(Json(remote)).bind(Json(decision.ignored)).bind(decision.conflict).bind(id)
        .execute(&mut *db).await?;
    for action in decision.actions {
        pushes.push(Push {
            id: local.id.clone(),
            kind: local.kind,
            tmdb: local.tmdb_id,
            status: decision.status,
            action,
        });
    }
    Ok(())
}
