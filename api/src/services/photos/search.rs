use super::{ASSET_LIMIT, METADATA_LIMIT, PhotoError, PhotoService, ProviderAsset, bounded_body};
use serde::Deserialize;
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Deserialize)]
struct Search {
    assets: Page,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<ProviderAsset>,
    next_cursor: Option<String>,
}

impl PhotoService {
    pub(super) async fn search_album(
        &self,
        id: Uuid,
        count: usize,
    ) -> Result<Vec<ProviderAsset>, PhotoError> {
        let unavailable = PhotoError::ProviderUnavailable;
        if count > ASSET_LIMIT {
            return Err(unavailable);
        }
        let url = self
            .base_url
            .join("search/metadata")
            .map_err(|_| PhotoError::ProviderUnavailable)?;
        let mut query = serde_json::json!({
            "filter": {"albumIds":{"any":[id]}},
            "withExif":true,
            "size":250
        });
        let mut seen = HashSet::new();
        let mut assets = Vec::new();
        while assets.len() < count {
            let response = self
                .client
                .post(url.clone())
                .json(&query)
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(|_| PhotoError::ProviderUnavailable)?;
            let bytes = bounded_body(response, METADATA_LIMIT)
                .await
                .map_err(|_| PhotoError::ProviderUnavailable)?;
            let Search { assets: page } =
                serde_json::from_slice(&bytes).map_err(|_| PhotoError::ProviderUnavailable)?;
            if assets.len() + page.items.len() > count
                || page.items.iter().any(|a| !seen.insert(a.id))
            {
                return Err(unavailable);
            }
            let empty = page.items.is_empty();
            assets.extend(page.items);
            let Some(cursor) = page.next_cursor else {
                break;
            };
            if empty || cursor.is_empty() || assets.len() == count || query["cursor"] == cursor {
                return Err(unavailable);
            }
            query["cursor"] = cursor.into();
        }
        Ok(assets)
    }
}
