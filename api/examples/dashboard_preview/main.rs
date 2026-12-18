use openhome_api::{
    AppState, auth, routes,
    services::{
        departures::DeparturesService,
        exchange_rates,
        ir::IrService,
        map::MapOrigin,
        noop_push,
        photos::PhotoService,
        route_loop::LoopPlanner,
        switchbot::SwitchbotService,
        weather::{WeatherLocation, WeatherService},
    },
};
use sqlx::sqlite::SqlitePoolOptions;
use tokio::net::TcpListener;

#[path = "../support/providers.rs"]
#[allow(dead_code)]
mod providers;

#[path = "../support/foods.rs"]
mod foods;

mod binder;
mod controls;
mod ecb;
mod hosts;
mod media;
mod noop;
mod photos;
mod prices;
mod reading;
mod seed;
mod stubs;

const API_KEY: &str = "synthetic-dashboard-api-key";
const DEFAULT_PORT: &str = "3101";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect("sqlite::memory:")
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let noop_db = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect("sqlite::memory:")
        .await?;
    noop_push::initialize(&noop_db).await?;
    noop::seed(&noop_db).await?;

    let ir = IrService::new(&stubs::ir_bridge().await?)?;
    let switchbot = SwitchbotService::new(&stubs::switchbot_bridge().await?)?;
    let weather = WeatherService::new(
        WeatherLocation::parse(Some("55.6869"), Some("12.5692"))?
            .ok_or_else(|| anyhow::anyhow!("demo location is required"))?,
        stubs::open_meteo().await?,
    )?;
    let departures = DeparturesService::configure(Some(&stubs::movia().await?), Some("1000"))?;
    let photos = PhotoService::new(
        photos::immich().await?,
        "synthetic-photo-key",
        photos::album_ids(),
    )?;
    let demo_origin = MapOrigin::parse(None, None, Some("true"))?;
    let planner = LoopPlanner::new(demo_origin, Some(providers::synthetic_provider().await?))?;
    let tmdb = media::tmdb().await?;
    let catalogue = binder::stand_in().await?;
    let optcg = catalogue.client.clone();
    let mode = ecb::mode();
    let ecb = ecb::ecb(mode).await?;
    if mode == ecb::Mode::MissedDay {
        tokio::spawn(ecb::next_pass(db.clone(), ecb.clone()));
    }
    tokio::spawn(exchange_rates::run_scheduler(db.clone(), ecb));
    let food_state = foods::FoodState::from_args();
    let foods = foods::synthetic_foods(food_state).await?;
    let (meal_photos, _meal_photo_dir) = foods::photo_store()?;
    let labels = providers::synthetic_open_food_facts().await?;
    if food_state == foods::FoodState::Ready {
        foods::seed_meals(&db, &foods, &meal_photos, &labels).await?;
    }

    let reading_providers = reading::start(db.clone()).await?;
    openhome_api::services::trakt::start(db.clone(), reading_providers.clone());
    let seed_db = db.clone();
    let picture_db = db.clone();
    let state = AppState { db, noop_db };
    let app = auth::protect(
        routes::health::router()
            .merge(routes::wishlist::router(None))
            .merge(openhome_api::services::integrations::router(
                reading_providers.clone(),
            ))
            .merge(routes::reading::router(reading_providers))
            .merge(routes::watchlist::router(Some(tmdb)))
            .merge(routes::cards::router(optcg.clone()))
            .merge(routes::binder::router(optcg))
            .merge(routes::important_dates::router())
            .merge(routes::map::router(demo_origin))
            .merge(routes::route_loop::router(planner))
            .merge(routes::photos::router(Some(photos)))
            .merge(routes::weather::router(Some(weather)))
            .merge(routes::departures::router(departures))
            .merge(routes::fitness_and_training())
            .merge(routes::nutrition::router(foods, meal_photos, labels))
            .with_state(state)
            .merge(hosts::router(seed_db.clone()).await?)
            .merge(routes::adguard::router(Some(
                openhome_api::services::adguard::AdguardService::new(
                    &controls::adguard().await?,
                    "demo",
                    "demo",
                    false,
                )?,
            )))
            .merge(routes::puzzles::router(
                controls::lichess().await?,
                None,
                false,
            )?)
            .merge(routes::ir::router(Some(ir)))
            .merge(routes::switchbot::router(Some(switchbot)))
            .layer(axum::middleware::from_fn(move |request, next| {
                media::wish_picture(picture_db.clone(), request, next)
            })),
        API_KEY,
    );
    let port = std::env::var("OPENHOME_PREVIEW_API_PORT").unwrap_or_else(|_| DEFAULT_PORT.into());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    let url = format!("http://{}", listener.local_addr()?);
    tokio::spawn(async move { axum::serve(listener, app).await });

    seed::household(&url, API_KEY, &seed_db).await?;
    if binder::history_mode() {
        prices::replay(&seed_db, &catalogue).await?;
        tokio::spawn(prices::restarts(seed_db.clone(), catalogue.client.clone()));
    }
    println!("{url}");
    tokio::signal::ctrl_c().await?;
    Ok(())
}
