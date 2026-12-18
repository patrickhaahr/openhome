use serde_json::Value;

use super::{Action, Client, Failure, MediaKind, collection, valid};

impl Client {
    pub(in crate::services::trakt) async fn watched(
        &self,
        kind: MediaKind,
        tmdb: i64,
        action: Action,
    ) -> Result<bool, Failure> {
        let (key, limit) = match (kind, action) {
            (MediaKind::Movie, Action::Movie) => ("movie", 1),
            (MediaKind::Series, Action::Episode(ep)) if valid(ep) => ("show", 250),
            _ => return Err(Failure::Invalid),
        };
        let matches: Vec<Value> = self.get(&format!("/search/tmdb/{tmdb}?type={key}")).await?;
        let [item] = matches.as_slice() else {
            return Err(Failure::Invalid);
        };
        if item["type"] != key || item[key]["ids"]["tmdb"] != tmdb {
            return Err(Failure::Invalid);
        }
        let id = item[key]["ids"]["trakt"]
            .as_i64()
            .filter(|id| *id > 0)
            .ok_or(Failure::Invalid)?;
        let path = format!("/sync/history/{}/{id}", collection(kind));
        let history: Vec<Value> = self.pages(&path, limit, "").await?;
        for entry in history {
            if entry[key]["ids"]["tmdb"] != tmdb {
                return Err(Failure::Invalid);
            }
            if let Action::Episode(ep) = action {
                let season = entry["episode"]["season"]
                    .as_i64()
                    .ok_or(Failure::Invalid)?;
                let number = entry["episode"]["number"]
                    .as_i64()
                    .ok_or(Failure::Invalid)?;
                if season != ep.season || number != ep.episode {
                    continue;
                }
            }
            return Ok(true);
        }
        Ok(false)
    }
}
