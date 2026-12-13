mod body_weight;
mod body_weight_retries;
mod exercise_progress;
mod exercise_retries;
mod exercises;
mod profile;
mod profile_revisions;
mod progress;
mod workout_edits;
mod workout_retries;
mod workouts;

use crate::common::request;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

async fn open_file_database(path: &std::path::Path) -> SqlitePool {
    let db = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true),
        )
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    db
}
