use anyhow::Context;
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use super::{BODY_WEIGHT_REPLAY, History, HistoryQuery, Receipt, validate_date};
use crate::error::{AppError, Result};
use crate::services::scale::Composition;

#[derive(Debug, Deserialize, Serialize)]
pub struct CreateBodyWeight {
    #[serde(skip_serializing)]
    request_id: Option<String>,
    date: String,
    weight_kg: f64,
}

#[derive(Debug, serde::Serialize)]
pub struct BodyWeightEntry {
    id: i64,
    date: String,
    weight_kg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    composition: Option<sqlx::types::Json<Composition>>,
}

pub(super) async fn list_body_weight(
    State(state): State<crate::AppState>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<BodyWeightEntry>>> {
    read_body_weight(&state.db, History::Page(query))
        .await
        .map(Json)
}

pub(super) async fn read_body_weight<'e>(
    db: impl sqlx::SqliteExecutor<'e>,
    history: History,
) -> Result<Vec<BodyWeightEntry>> {
    let (from, to, limit) = history.bounds();
    let entries = sqlx::query_as!(
        BodyWeightEntry,
        r#"
        SELECT CAST(id AS INTEGER) AS "id!: i64",
               CAST(date AS TEXT)  AS "date!: String",
               weight_kg,
               bf700_composition AS "composition?: _"
        FROM body_weight
        WHERE ($1 IS NULL OR date >= $1)
          AND ($2 IS NULL OR date <= $2)
        ORDER BY date, id
        LIMIT $3
        "#,
        from,
        to,
        limit
    )
    .fetch_all(db)
    .await
    .context("Failed to list body weight")?;

    Ok(entries)
}

async fn replay_body_weight(
    state: &crate::AppState,
    receipt: &Receipt,
) -> Result<Option<BodyWeightEntry>> {
    let Some(stored) = sqlx::query!(
        "SELECT body_weight_id, request FROM body_weight_receipts WHERE request_id = $1",
        receipt.request_id
    )
    .fetch_optional(&state.db)
    .await
    .context("Failed to read body weight receipt")?
    else {
        return Ok(None);
    };
    let body_weight_id =
        receipt.target(&stored.request, stored.body_weight_id, &BODY_WEIGHT_REPLAY)?;
    let entry = sqlx::query_as!(
        BodyWeightEntry,
        r#"
        SELECT CAST(id AS INTEGER) AS "id!: i64",
               CAST(date AS TEXT)  AS "date!: String",
               weight_kg,
               bf700_composition AS "composition?: _"
        FROM body_weight
        WHERE id = $1
        "#,
        body_weight_id
    )
    .fetch_one(&state.db)
    .await
    .context("Failed to read body weight")?;
    Ok(Some(entry))
}

pub(super) async fn create_body_weight(
    State(state): State<crate::AppState>,
    Json(mut payload): Json<CreateBodyWeight>,
) -> Result<(StatusCode, Json<BodyWeightEntry>)> {
    payload.date = validate_date(&payload.date)?;
    if payload.weight_kg <= 0.0 {
        return Err(AppError::Validation(
            "weight_kg must be greater than zero".to_string(),
        ));
    }
    let receipt = Receipt::for_create(payload.request_id.as_deref(), &payload)?;
    if let Some(receipt) = &receipt
        && let Some(entry) = replay_body_weight(&state, receipt).await?
    {
        return Ok((StatusCode::OK, Json(entry)));
    }

    let mut tx = state
        .db
        .begin()
        .await
        .context("Failed to start transaction")?;

    let inserted = sqlx::query_as!(
        BodyWeightEntry,
        r#"
        INSERT INTO body_weight (date, weight_kg)
        VALUES ($1, $2)
        RETURNING CAST(id AS INTEGER) AS "id!: i64",
                  CAST(date AS TEXT)  AS "date!: String",
                  weight_kg,
                  bf700_composition AS "composition?: _"
        "#,
        payload.date,
        payload.weight_kg
    )
    .fetch_one(&mut *tx)
    .await;
    let entry = match inserted {
        Ok(entry) => entry,
        Err(error) => {
            tx.rollback()
                .await
                .context("Failed to roll back transaction")?;
            if let Some(receipt) = &receipt
                && let Some(entry) = replay_body_weight(&state, receipt).await?
            {
                return Ok((StatusCode::OK, Json(entry)));
            }
            return Err(match error {
                sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                    AppError::Conflict(format!(
                        "Body weight for date '{}' already recorded",
                        payload.date
                    ))
                }
                other => anyhow::Error::new(other)
                    .context("Failed to record body weight")
                    .into(),
            });
        }
    };

    if let Some(receipt) = &receipt {
        let claimed = sqlx::query_scalar!(
            r#"
            INSERT INTO body_weight_receipts (request_id, body_weight_id, request)
            VALUES ($1, $2, $3)
            ON CONFLICT (request_id) DO NOTHING
            RETURNING request_id
            "#,
            receipt.request_id,
            entry.id,
            receipt.request
        )
        .fetch_optional(&mut *tx)
        .await
        .context("Failed to store receipt")?;
        if claimed.is_none() {
            tx.rollback()
                .await
                .context("Failed to roll back transaction")?;
            let entry = replay_body_weight(&state, receipt).await?.ok_or_else(|| {
                AppError::Conflict("Retry receipt unavailable; list body weight first".into())
            })?;
            return Ok((StatusCode::OK, Json(entry)));
        }
    }
    tx.commit().await.context("Failed to commit transaction")?;

    Ok((StatusCode::CREATED, Json(entry)))
}
