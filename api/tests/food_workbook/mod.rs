pub(super) mod builder;
pub(super) mod dataset_v1;
pub(super) mod dataset_v2;

mod food_database;

use crate::common::API_KEY;
use axum::Router;
use builder::sha256;
use openhome_api::{
    AppState, auth, db, routes,
    services::nutrition::{
        food_database::{DatasetPin, FoodDatabase, FoodImport},
        meal_photos::MealPhotos,
        open_food_facts::OpenFoodFacts,
    },
};
use tempfile::TempDir;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method, matchers::path};

async fn open(dir: &TempDir, pin: DatasetPin) -> (FoodDatabase, Option<FoodImport>) {
    let url = format!("sqlite:{}", dir.path().join("food.db").display());
    let pool = db::connect_sqlite(&url).await.unwrap();
    FoodDatabase::open(pool, pin, dir.path().join("food-dataset"))
        .await
        .unwrap()
}

pub fn pin(server: &MockServer, version: &str, sha256: String) -> DatasetPin {
    DatasetPin {
        version: version.into(),
        url: format!("{}/files/{version}.xlsx", server.uri())
            .parse()
            .unwrap(),
        sha256,
    }
}

pub async fn import(
    server: &MockServer,
    dir: &TempDir,
    version: &str,
    bytes: Vec<u8>,
) -> FoodDatabase {
    let pin = pin(server, version, sha256(&bytes));
    Mock::given(method("GET"))
        .and(path(pin.url.path()))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
        .mount(server)
        .await;
    let (foods, import) = open(dir, pin).await;
    import.expect("a new pin imports").run().await;
    foods
}

pub async fn importing(server: &MockServer, dir: &TempDir) -> FoodDatabase {
    let (foods, import) = open(dir, pin(server, "never", sha256(b"never served"))).await;
    assert!(import.is_some());
    foods
}

pub fn nutrition_app(
    dir: &TempDir,
    foods: FoodDatabase,
    state: AppState,
    provider: Option<&MockServer>,
) -> Router {
    let url = provider.map_or_else(
        || "http://127.0.0.1:9/".to_owned(),
        |server| format!("{}/", server.uri()),
    );
    let labels = OpenFoodFacts::new(url.parse().unwrap()).unwrap();
    let photos = MealPhotos::new(dir.path().join("meal-photos"));
    auth::protect(
        routes::nutrition::router(foods, photos, labels).with_state(state),
        API_KEY,
    )
}
