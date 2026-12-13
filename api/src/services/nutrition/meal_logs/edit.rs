use super::{
    EditMealLog, MealLog, MealLogError, PhotoColumns, PreparedPortion, Result, check_items, doses,
    eaten_at, find, insert_portions, not_found, note, portions, prepare, prepare_doses,
    store_photo, utc_text,
};
use crate::services::nutrition::food_database::FoodDatabase;
use crate::services::nutrition::meal_photos::{MealPhotos, Upload};
use crate::services::nutrition::supplements::{self, StoredDose};
use crate::services::request::Patch;
use crate::services::training::calendar::CalendarDay;
use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

enum PhotoChange {
    Keep,
    Remove,
    Replace(Upload),
}

#[derive(Default)]
struct Changes {
    eaten_at: Option<DateTime<Utc>>,
    note: Patch<String>,
    portions: Option<Vec<PreparedPortion>>,
    doses: Option<Vec<StoredDose>>,
}

pub async fn update_meal_log(
    db: &SqlitePool,
    foods: &FoodDatabase,
    photos: &MealPhotos,
    id: &str,
    edit: EditMealLog,
) -> Result<MealLog> {
    let at = edit
        .eaten_at
        .non_null("eaten_at", MealLogError::Validation)?
        .map(|value| eaten_at(&value, Utc::now()))
        .transpose()?;
    let note = match edit.note {
        Patch::Missing => Patch::Missing,
        Patch::Value(value) => Patch::Value(note(value)?),
    };
    let replacement = edit
        .portions
        .non_null("portions", MealLogError::Validation)?
        .map(portions)
        .transpose()?;
    let dose_replacement = edit
        .supplement_doses
        .non_null("supplement_doses", MealLogError::Validation)?
        .map(doses)
        .transpose()?;
    let photo = match edit.photo {
        Patch::Missing => PhotoChange::Keep,
        Patch::Value(None) => PhotoChange::Remove,
        Patch::Value(Some(text)) => PhotoChange::Replace(Upload::from_base64(&text)?),
    };
    let current = find(db, id).await?.ok_or_else(not_found)?;
    check_items(
        replacement
            .as_ref()
            .map_or(current.portions.len(), Vec::len),
        dose_replacement
            .as_ref()
            .map_or(current.supplement_doses.len(), Vec::len),
    )?;
    let portions = match replacement {
        Some(requests) => Some(prepare(db, foods, &requests).await?),
        None => None,
    };
    let doses = match dose_replacement {
        Some(doses) => Some(prepare_doses(db, &doses).await?),
        None => None,
    };
    apply(
        db,
        photos,
        id,
        Changes {
            eaten_at: at,
            note,
            portions,
            doses,
        },
        photo,
    )
    .await
}

pub async fn replace_photo(
    db: &SqlitePool,
    photos: &MealPhotos,
    id: &str,
    upload: Upload,
) -> Result<MealLog> {
    if find(db, id).await?.is_none() {
        return Err(not_found());
    }
    apply(
        db,
        photos,
        id,
        Changes::default(),
        PhotoChange::Replace(upload),
    )
    .await
}

async fn apply(
    db: &SqlitePool,
    photos: &MealPhotos,
    id: &str,
    changes: Changes,
    photo: PhotoChange,
) -> Result<MealLog> {
    let (photo_supplied, photo) = match photo {
        PhotoChange::Keep => (false, None),
        PhotoChange::Remove => (true, None),
        PhotoChange::Replace(upload) => (true, Some(store_photo(photos, upload).await?)),
    };
    let columns = photo_supplied.then(|| PhotoColumns::of(photo.as_ref()));
    match write_changes(db, id, changes, columns).await {
        Ok(replaced) => {
            if let Some(replaced) = replaced {
                photos.remove(&replaced).await;
            }
        }
        Err(error) => {
            if let Some(photo) = &photo {
                photos.remove(&photo.id).await;
            }
            return Err(error);
        }
    }
    find(db, id).await?.ok_or_else(not_found)
}

async fn write_changes(
    db: &SqlitePool,
    id: &str,
    changes: Changes,
    photo: Option<PhotoColumns>,
) -> Result<Option<String>> {
    let stored_at = changes.eaten_at.map(utc_text);
    let day = changes.eaten_at.map(|at| CalendarDay::of(at).to_string());
    let (note_supplied, note) = changes.note.into_parts();
    let photo_supplied = photo.is_some();
    let photo = photo.unwrap_or_default();
    let mut transaction = db.begin().await?;
    let Some(previous) = sqlx::query_scalar!("SELECT photo_id FROM meal_logs WHERE id = ?", id)
        .fetch_optional(&mut *transaction)
        .await?
    else {
        return Err(not_found());
    };
    sqlx::query!(
        r#"UPDATE meal_logs SET eaten_at = COALESCE(?1, eaten_at), day = COALESCE(?2, day),
        note = CASE WHEN ?3 THEN ?4 ELSE note END,
        photo_id = CASE WHEN ?5 THEN ?6 ELSE photo_id END,
        photo_width = CASE WHEN ?5 THEN ?7 ELSE photo_width END,
        photo_height = CASE WHEN ?5 THEN ?8 ELSE photo_height END,
        photo_thumbnail_width = CASE WHEN ?5 THEN ?9 ELSE photo_thumbnail_width END,
        photo_thumbnail_height = CASE WHEN ?5 THEN ?10 ELSE photo_thumbnail_height END,
        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        WHERE id = ?11"#,
        stored_at,
        day,
        note_supplied,
        note,
        photo_supplied,
        photo.id,
        photo.width,
        photo.height,
        photo.thumbnail_width,
        photo.thumbnail_height,
        id
    )
    .execute(&mut *transaction)
    .await?;
    if let Some(portions) = changes.portions {
        sqlx::query!("DELETE FROM meal_log_portions WHERE meal_log_id = ?", id)
            .execute(&mut *transaction)
            .await?;
        insert_portions(&mut transaction, id, &portions).await?;
    }
    if let Some(doses) = changes.doses {
        sqlx::query!(
            "DELETE FROM meal_log_supplement_doses WHERE meal_log_id = ?",
            id
        )
        .execute(&mut *transaction)
        .await?;
        supplements::insert_log_doses(&mut transaction, id, &doses).await?;
    }
    transaction.commit().await?;
    Ok(previous.filter(|_| photo_supplied))
}

pub async fn delete_meal_log(db: &SqlitePool, photos: &MealPhotos, id: &str) -> Result<()> {
    let Some(photo_id) =
        sqlx::query_scalar!("DELETE FROM meal_logs WHERE id = ? RETURNING photo_id", id)
            .fetch_optional(db)
            .await?
    else {
        return Err(not_found());
    };
    if let Some(photo_id) = photo_id {
        photos.remove(&photo_id).await;
    }
    Ok(())
}
