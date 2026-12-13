pub mod figures;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use self::figures::{Elapsed, Milestone, Next};
use super::request::{Patch, calendar_date, parse_request_id, text};

#[derive(Debug, thiserror::Error)]
pub enum ImportantDateError {
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("Important Date database operation failed")]
    Database(#[from] sqlx::Error),
}

type Result<T> = std::result::Result<T, ImportantDateError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum DateKind {
    Since,
    Yearly,
}

#[derive(Debug, Serialize)]
pub struct ImportantDate {
    pub id: String,
    pub title: String,
    pub date: NaiveDate,
    pub kind: DateKind,
    pub person_ids: Vec<String>,
    pub show_when_idle: bool,
    pub elapsed: Option<Elapsed>,
    pub next: Next,
    pub milestone: Option<Milestone>,
}

#[derive(Debug, Serialize)]
pub struct ImportantDates {
    pub on: NaiveDate,
    pub dates: Vec<ImportantDate>,
}

struct Row {
    id: String,
    title: String,
    date: String,
    kind: DateKind,
    show_when_idle: bool,
    person_ids: Option<String>,
}

impl Row {
    fn figure(self, on: NaiveDate) -> Result<ImportantDate> {
        let date = calendar_date(&self.date, "date").map_err(ImportantDateError::Validation)?;
        let elapsed = figures::elapsed(date, on);
        let next = figures::next(date, on);
        Ok(ImportantDate {
            elapsed,
            next,
            milestone: figures::milestone(self.kind, elapsed, next),
            id: self.id,
            title: self.title,
            date,
            kind: self.kind,
            person_ids: self
                .person_ids
                .map(|ids| ids.split(',').map(str::to_owned).collect())
                .unwrap_or_default(),
            show_when_idle: self.show_when_idle,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatesQuery {
    pub on: Option<String>,
    pub show_when_idle: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnQuery {
    pub on: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddDate {
    pub title: String,
    pub date: String,
    pub kind: DateKind,
    pub person_ids: Vec<String>,
    #[serde(default)]
    pub show_when_idle: bool,
    pub request_id: String,
}

#[derive(Serialize)]
pub struct Addition {
    pub important_date: ImportantDate,
    pub replayed: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditDate {
    #[serde(default)]
    pub title: Patch<String>,
    #[serde(default)]
    pub date: Patch<String>,
    #[serde(default)]
    pub kind: Patch<DateKind>,
    #[serde(default)]
    pub person_ids: Patch<Vec<String>>,
    #[serde(default)]
    pub show_when_idle: Patch<bool>,
}

struct AdditionReceipt {
    date_id: String,
    title: String,
    date: String,
    kind: DateKind,
    person_ids: String,
    show_when_idle: bool,
}

pub fn resolve_on(on: Option<&str>) -> Result<NaiveDate> {
    on.map_or_else(
        || Ok(figures::day_at(chrono::Utc::now())),
        |value| calendar_date(value, "on").map_err(ImportantDateError::Validation),
    )
}

async fn people(db: &SqlitePool, ids: &[String]) -> Result<Vec<String>> {
    let mut sorted: Vec<String> = ids.iter().map(|id| id.trim().to_owned()).collect();
    sorted.sort();
    if sorted.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(ImportantDateError::Validation(
            "person_ids must list each Household User once".into(),
        ));
    }
    for id in &sorted {
        if sqlx::query!("SELECT id FROM household_users WHERE id = ?", id)
            .fetch_optional(db)
            .await?
            .is_none()
        {
            return Err(ImportantDateError::NotFound(
                "Household User not found; discover household users first".into(),
            ));
        }
    }
    Ok(sorted)
}

async fn rows(db: &SqlitePool, id: Option<&str>) -> Result<Vec<Row>> {
    Ok(sqlx::query_as!(
        Row,
        r#"SELECT d.id AS "id!", d.title, d.date, d.kind AS "kind: DateKind", d.show_when_idle AS "show_when_idle: bool",
        (SELECT group_concat(person_id, ',') FROM (SELECT p.person_id FROM important_date_people p
            JOIN household_users u ON u.id = p.person_id WHERE p.date_id = d.id ORDER BY u.name, u.id)) AS "person_ids?: String"
        FROM important_dates d WHERE (? IS NULL OR d.id = ?)"#,
        id,
        id
    )
    .fetch_all(db)
    .await?)
}

pub async fn dates(db: &SqlitePool, query: &DatesQuery) -> Result<ImportantDates> {
    let on = resolve_on(query.on.as_deref())?;
    let mut dates = rows(db, None)
        .await?
        .into_iter()
        .filter(|row| {
            query
                .show_when_idle
                .is_none_or(|idle| row.show_when_idle == idle)
        })
        .map(|row| row.figure(on))
        .collect::<Result<Vec<_>>>()?;
    dates.sort_by(|a, b| {
        let key = |value: &ImportantDate| match value.kind {
            DateKind::Since => (0, value.date),
            DateKind::Yearly => (1, value.next.date),
        };
        key(a)
            .cmp(&key(b))
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(ImportantDates { on, dates })
}

pub async fn date(db: &SqlitePool, id: &str, on: NaiveDate) -> Result<ImportantDate> {
    rows(db, Some(id))
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| ImportantDateError::NotFound("Important Date not found".into()))?
        .figure(on)
}

impl AdditionReceipt {
    async fn replay(self, db: &SqlitePool, request: &AddDate, people: &str) -> Result<Addition> {
        if self.title != request.title
            || self.date != request.date
            || self.kind != request.kind
            || self.person_ids != people
            || self.show_when_idle != request.show_when_idle
        {
            return Err(ImportantDateError::Conflict(
                "request_id was already used for a different addition; use a new ID for a new request".into(),
            ));
        }
        let important_date = date(db, &self.date_id, resolve_on(None)?)
            .await
            .map_err(|error| match error {
                ImportantDateError::NotFound(_) => ImportantDateError::Conflict(
                    "The retried date was removed; use a new request_id to add it again".into(),
                ),
                other => other,
            })?;
        Ok(Addition {
            important_date,
            replayed: true,
        })
    }
}

async fn previous(db: &SqlitePool, request_id: &str) -> Result<Option<AdditionReceipt>> {
    Ok(sqlx::query_as!(
        AdditionReceipt,
        r#"SELECT date_id, title, date, kind AS "kind: DateKind", person_ids, show_when_idle AS "show_when_idle: bool"
        FROM important_date_addition_receipts WHERE request_id = ?"#,
        request_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn add_date(db: &SqlitePool, mut request: AddDate) -> Result<Addition> {
    request.title = text(&request.title, "title", 200).map_err(ImportantDateError::Validation)?;
    request.request_id =
        parse_request_id(&request.request_id).map_err(ImportantDateError::Validation)?;
    calendar_date(&request.date, "date").map_err(ImportantDateError::Validation)?;
    let mut tagged: Vec<String> = request
        .person_ids
        .iter()
        .map(|id| id.trim().to_owned())
        .collect();
    tagged.sort();
    let receipt_people = tagged.join(",");
    if let Some(receipt) = previous(db, &request.request_id).await? {
        return receipt.replay(db, &request, &receipt_people).await;
    }
    let tagged = people(db, &request.person_ids).await?;
    let id = Uuid::new_v4().to_string();
    let mut transaction = db.begin().await?;
    let claimed = sqlx::query!(
        "INSERT INTO important_date_addition_receipts (request_id, date_id, title, date, kind, person_ids, show_when_idle) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(request_id) DO NOTHING RETURNING request_id",
        request.request_id, id, request.title, request.date, request.kind, receipt_people, request.show_when_idle)
        .fetch_optional(&mut *transaction).await?;
    if claimed.is_none() {
        transaction.rollback().await?;
        return previous(db, &request.request_id)
            .await?
            .ok_or_else(|| {
                ImportantDateError::Conflict(
                    "Retry receipt unavailable; refresh before trying again".into(),
                )
            })?
            .replay(db, &request, &receipt_people)
            .await;
    }
    sqlx::query!(
        "INSERT INTO important_dates (id, title, date, kind, show_when_idle) VALUES (?, ?, ?, ?, ?)",
        id,
        request.title,
        request.date,
        request.kind,
        request.show_when_idle
    )
    .execute(&mut *transaction)
    .await?;
    for person in &tagged {
        sqlx::query!(
            "INSERT INTO important_date_people (date_id, person_id) VALUES (?, ?)",
            id,
            person
        )
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(Addition {
        important_date: date(db, &id, resolve_on(None)?).await?,
        replayed: false,
    })
}

pub async fn edit_date(db: &SqlitePool, id: &str, request: EditDate) -> Result<ImportantDate> {
    let title = request
        .title
        .non_null("title", ImportantDateError::Validation)?
        .map(|value| text(&value, "title", 200).map_err(ImportantDateError::Validation))
        .transpose()?;
    let day = request
        .date
        .non_null("date", ImportantDateError::Validation)?;
    if let Some(value) = &day {
        calendar_date(value, "date").map_err(ImportantDateError::Validation)?;
    }
    let kind = request
        .kind
        .non_null("kind", ImportantDateError::Validation)?;
    let show_when_idle = request
        .show_when_idle
        .non_null("show_when_idle", ImportantDateError::Validation)?;
    let tagged = match request
        .person_ids
        .non_null("person_ids", ImportantDateError::Validation)?
    {
        Some(ids) => Some(people(db, &ids).await?),
        None => None,
    };
    let mut transaction = db.begin().await?;
    let updated = sqlx::query!(
        "UPDATE important_dates SET title = COALESCE(?, title), date = COALESCE(?, date), kind = COALESCE(?, kind), show_when_idle = COALESCE(?, show_when_idle) WHERE id = ? RETURNING id",
        title, day, kind, show_when_idle, id)
        .fetch_optional(&mut *transaction)
        .await?;
    if updated.is_none() {
        return Err(ImportantDateError::NotFound(
            "Important Date not found".into(),
        ));
    }
    if let Some(tagged) = tagged {
        sqlx::query!("DELETE FROM important_date_people WHERE date_id = ?", id)
            .execute(&mut *transaction)
            .await?;
        for person in &tagged {
            sqlx::query!(
                "INSERT INTO important_date_people (date_id, person_id) VALUES (?, ?)",
                id,
                person
            )
            .execute(&mut *transaction)
            .await?;
        }
    }
    transaction.commit().await?;
    date(db, id, resolve_on(None)?).await
}

pub async fn remove_date(db: &SqlitePool, id: &str) -> Result<()> {
    let removed = sqlx::query!("DELETE FROM important_dates WHERE id = ?", id)
        .execute(db)
        .await?;
    if removed.rows_affected() == 0 {
        return Err(ImportantDateError::NotFound(
            "Important Date not found".into(),
        ));
    }
    Ok(())
}
