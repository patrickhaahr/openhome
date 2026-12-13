use serde_json::Value;

mod manual_plans;
mod states;
mod tmdb;

fn entry_path(owner: &Value, entry: &Value) -> String {
    format!(
        "/api/household-users/{}/watchlist/entries/{}",
        owner["id"].as_str().unwrap(),
        entry["id"].as_str().unwrap()
    )
}
