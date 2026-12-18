use axum::{Json, Router, http::StatusCode};
use tower_http::compression::{CompressionLayer, CompressionLevel, predicate::SizeAbove};

pub mod adguard;
pub mod backlight;
pub mod binder;
pub mod cards;
pub mod departures;
pub mod fitness;
pub mod health;
pub mod hosts;
pub mod important_dates;
pub mod ir;
pub mod map;
pub mod noop_push;
pub mod nutrition;
pub mod photos;
pub mod puzzles;
pub mod reading;
pub mod route_loop;
pub mod switchbot;
pub mod training;
pub mod watchlist;
pub mod weather;
pub mod wishlist;

pub fn fitness_and_training() -> Router<crate::AppState> {
    fitness::router().merge(training::router()).layer(
        CompressionLayer::new()
            .quality(CompressionLevel::Fastest)
            .compress_when(SizeAbove::new(1024)),
    )
}

fn creation_response<T>(already_exists: bool, value: T) -> (StatusCode, Json<T>) {
    let status = if already_exists {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    (status, Json(value))
}
