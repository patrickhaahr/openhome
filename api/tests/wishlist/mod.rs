use crate::common::request;
use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};

mod additions;
mod management;

async fn list(app: &Router, owner: &Value, name: &str) -> Value {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/wishlists",
        json!({"owner_id":owner["id"],"name":name}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body
}
