use crate::{
    error::{AppError, Result, error_response},
    services::upstream::{USER_AGENT, bounded_body},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{NaiveDate, Utc};
use cozy_chess::{
    Board,
    util::{parse_san_move, parse_uci_move},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

#[derive(Deserialize)]
struct Game {
    pgn: String,
}
#[derive(Deserialize)]
struct Provider {
    game: Game,
    puzzle: Details,
}
#[derive(Deserialize)]
struct Details {
    id: String,
    rating: u16,
    themes: Vec<String>,
    solution: Vec<String>,
}
#[derive(Clone, Serialize)]
struct Position {
    id: String,
    rating: u16,
    themes: Vec<String>,
    fen: String,
    personalized: bool,
    rated_available: bool,
}
struct Puzzle {
    start: Position,
    line: Vec<String>,
    positions: Vec<String>,
    attempt: Attempt,
}

impl Puzzle {
    fn parse(Provider { game, puzzle }: Provider, personalized: bool) -> Option<Self> {
        if puzzle.id.len() != 5
            || !puzzle.id.bytes().all(|b| b.is_ascii_alphanumeric())
            || puzzle.solution.len().is_multiple_of(2)
            || puzzle.solution.len() > 99
            || game.pgn.trim().is_empty()
        {
            return None;
        }
        let mut board = Board::default();
        for san in game.pgn.split_whitespace() {
            board.try_play(parse_san_move(&board, san).ok()?).ok()?;
        }
        let start = Position {
            id: puzzle.id,
            rating: puzzle.rating,
            themes: puzzle.themes,
            fen: board.to_string(),
            personalized,
            rated_available: false,
        };
        let mut positions = vec![start.fen.clone()];
        for mv in &puzzle.solution {
            board.try_play(parse_uci_move(&board, mv).ok()?).ok()?;
            positions.push(board.to_string());
        }
        Some(Self {
            start,
            line: puzzle.solution,
            positions,
            attempt: Attempt::Practice,
        })
    }

    fn guess(&self, moves: &[String]) -> Result<Feedback> {
        let Some((mv, prefix)) = moves.split_last() else {
            return Err(invalid());
        };
        let n = prefix.len();
        if !n.is_multiple_of(2) || n >= self.line.len() || prefix != &self.line[..n] {
            return Err(invalid());
        }
        let correct = mv == &self.line[n];
        let reply = correct.then(|| self.line.get(n + 1).cloned()).flatten();
        let end = if correct {
            (n + 2).min(self.line.len())
        } else {
            n
        };
        let board = Board::from_fen(&self.positions[n], false).map_err(|_| invalid())?;
        let illegal = !correct && !parse_uci_move(&board, mv).is_ok_and(|m| board.is_legal(m));
        Ok(Feedback {
            illegal,
            rating: None,
            correct,
            solved: end == self.line.len(),
            reply,
            fen: self.positions[end].clone(),
        })
    }
}
fn invalid() -> AppError {
    AppError::Validation("Invalid puzzle line".into())
}

enum FetchError {
    Unavailable,
    RateLimited,
    TokenRejected,
}

impl IntoResponse for FetchError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Lichess puzzles unavailable. Try again later.",
            ),
            Self::TokenRejected => (
                StatusCode::FAILED_DEPENDENCY,
                "Lichess rejected puzzle access.",
            ),
            Self::RateLimited => (
                StatusCode::TOO_MANY_REQUESTS,
                "Lichess is rate limiting requests. Try again in a minute.",
            ),
        };
        error_response(status, None, message)
    }
}

#[derive(Serialize)]
struct Feedback {
    illegal: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating: Option<Rating>,
    correct: bool,
    solved: bool,
    reply: Option<String>,
    fen: String,
}
#[derive(Serialize, Deserialize)]
struct Line {
    moves: Vec<String>,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Rating {
    Won,
    Lost,
    Unknown,
    Unsent,
}

enum Attempt {
    Practice,
    Active { provider_id: String, ply: usize },
    Finished(Rating),
}

#[derive(Serialize)]
struct Solution {
    moves: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating: Option<Rating>,
}

#[derive(Default)]
struct Cache {
    daily: Option<(NaiveDate, Puzzle)>,
    recent: VecDeque<Puzzle>,
    retry: Option<Instant>,
}

impl Cache {
    fn find(&mut self, id: &str) -> Result<&mut Puzzle> {
        self.daily
            .iter_mut()
            .map(|(_, p)| p)
            .chain(&mut self.recent)
            .find(|p| p.start.id == id)
            .ok_or_else(|| AppError::NotFound("Puzzle expired. Load another puzzle.".into()))
    }
}

struct Service {
    client: reqwest::Client,
    base: String,
    token: Option<String>,
    rated: bool,
    cache: Mutex<Cache>,
}
type Shared = Arc<Service>;

pub fn router(base: String, token: Option<String>, rated: bool) -> anyhow::Result<Router> {
    let token = token.filter(|value| !value.trim().is_empty());
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()?;
    Ok(Router::new()
        .route(
            "/api/puzzles/daily",
            get(|State(service): State<Shared>| async move { fetch(&service, Kind::Daily).await }),
        )
        .route(
            "/api/puzzles/next",
            get(|State(service): State<Shared>| async move { fetch(&service, Kind::Next).await }),
        )
        .route(
            "/api/puzzles/rated",
            post(|State(service): State<Shared>| async move { fetch(&service, Kind::Rated).await }),
        )
        .route("/api/puzzles/{id}/guess", post(guess))
        .route("/api/puzzles/{id}/solution", get(solution).post(reveal))
        .with_state(Arc::new(Service {
            client,
            base,
            rated: rated && token.is_some(),
            token,
            cache: Mutex::default(),
        })))
}

enum Kind {
    Daily,
    Next,
    Rated,
}

async fn fetch(service: &Service, kind: Kind) -> std::result::Result<Json<Position>, FetchError> {
    let daily = matches!(kind, Kind::Daily);
    if matches!(kind, Kind::Rated) && !service.rated {
        return Err(FetchError::TokenRejected);
    }
    let mut cache = service.cache.lock().await;
    let today = Utc::now().date_naive();
    if daily
        && let Some((date, puzzle)) = &cache.daily
        && *date == today
    {
        return Ok(Json(puzzle.start.clone()));
    }
    if cache.retry.is_some_and(|until| until > Instant::now()) {
        return Err(FetchError::RateLimited);
    }
    let path = if daily { "daily" } else { "next" };
    let mut request = service.client.get(format!("{}/{path}", service.base));
    let token = service.token.as_ref().filter(|_| !daily);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.map_err(|_| FetchError::Unavailable)?;
    if token.is_some()
        && matches!(
            response.status(),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
        )
    {
        return Err(FetchError::TokenRejected);
    }
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        cache.retry = Some(Instant::now() + Duration::from_secs(60));
        return Err(FetchError::RateLimited);
    }
    let bytes = bounded_body(
        response
            .error_for_status()
            .map_err(|_| FetchError::Unavailable)?,
        64 * 1024,
    )
    .await
    .map_err(|_| FetchError::Unavailable)?;
    let mut puzzle = serde_json::from_slice(&bytes)
        .ok()
        .and_then(|provider| Puzzle::parse(provider, token.is_some()))
        .ok_or(FetchError::Unavailable)?;
    puzzle.start.rated_available = service.rated;
    if matches!(kind, Kind::Rated) {
        let provider_id = std::mem::replace(&mut puzzle.start.id, uuid::Uuid::new_v4().to_string());
        puzzle.attempt = Attempt::Active {
            provider_id,
            ply: 0,
        };
    }
    let result = Json(puzzle.start.clone());
    if daily {
        cache.daily = Some((today, puzzle));
    } else {
        cache.recent.push_front(puzzle);
        cache.recent.truncate(32);
    }
    Ok(result)
}
async fn guess(
    State(service): State<Shared>,
    Path(id): Path<String>,
    Json(line): Json<Line>,
) -> Result<Json<Feedback>> {
    let mut cache = service.cache.lock().await;
    let puzzle = cache.find(&id)?;
    let mut feedback = puzzle.guess(&line.moves)?;
    if let Attempt::Active { ply, .. } = &mut puzzle.attempt {
        let n = line.moves.len() - 1;
        if n > *ply || (n < *ply && !feedback.correct) {
            return Err(invalid());
        }
        if feedback.correct && !feedback.solved {
            *ply = (*ply).max(n + 2);
        }
    }
    if !feedback.illegal && (!feedback.correct || feedback.solved) {
        feedback.rating = cache.finish(&service, &id, feedback.solved).await?;
    }
    Ok(Json(feedback))
}

async fn solution(State(service): State<Shared>, Path(id): Path<String>) -> Result<Json<Solution>> {
    let mut cache = service.cache.lock().await;
    let puzzle = cache.find(&id)?;
    if !matches!(puzzle.attempt, Attempt::Practice) {
        return Err(invalid());
    }
    Ok(Json(Solution {
        moves: puzzle.line.clone(),
        rating: None,
    }))
}

async fn reveal(State(service): State<Shared>, Path(id): Path<String>) -> Result<Json<Solution>> {
    let mut cache = service.cache.lock().await;
    let rating = cache.finish(&service, &id, false).await?;
    Ok(Json(Solution {
        moves: cache.find(&id)?.line.clone(),
        rating,
    }))
}

impl Cache {
    async fn finish(&mut self, service: &Service, id: &str, win: bool) -> Result<Option<Rating>> {
        let attempt = &mut self.find(id)?.attempt;
        let provider_id = match attempt {
            Attempt::Practice => return Ok(None),
            Attempt::Finished(result) => return Ok(Some(*result)),
            Attempt::Active { provider_id, .. } => provider_id.clone(),
        };
        *attempt = Attempt::Finished(Rating::Unknown);
        let result = if self.retry.is_some_and(|until| until > Instant::now()) {
            Rating::Unsent
        } else {
            self.submit(service, &provider_id, win).await
        };
        self.find(id)?.attempt = Attempt::Finished(result);
        Ok(Some(result))
    }

    async fn submit(&mut self, service: &Service, id: &str, win: bool) -> Rating {
        let Some(token) = &service.token else {
            return Rating::Unsent;
        };
        let Ok(response) = service
            .client
            .post(format!("{}/batch/mix?nb=0", service.base))
            .bearer_auth(token)
            .json(&serde_json::json!({"solutions":[{"id":id,"win":win,"rated":true}]}))
            .send()
            .await
        else {
            return Rating::Unknown;
        };
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            self.retry = Some(Instant::now() + Duration::from_secs(60));
        }
        if response.status().is_client_error() {
            return Rating::Unsent;
        }
        if !response.status().is_success() {
            return Rating::Unknown;
        }
        let Ok(bytes) = bounded_body(response, 64 * 1024).await else {
            return Rating::Unknown;
        };
        let Ok(body) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return Rating::Unknown;
        };
        let round = &body["rounds"][0];
        if round["id"] != id || round["win"] != win {
            return Rating::Unknown;
        }
        if win { Rating::Won } else { Rating::Lost }
    }
}
