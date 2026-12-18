mod anilist;
mod hardcover;
mod metron;

use super::{Failure, Providers, client};
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub provider: String,
    pub external_id: String,
    pub title: String,
    pub format: String,
    pub unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synopsis: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_order: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapters: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publishing_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub artists: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub arcs: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<String>,
}

impl Providers {
    pub(crate) async fn search(
        &self,
        owner: &str,
        provider: &str,
        q: &str,
    ) -> Result<Vec<Record>, Failure> {
        let (url, token) = self.credentials(owner, provider)?;
        let client = client()?;
        match provider {
            "metron" => metron::search(&client, &url, token, q).await,
            "hardcover" => hardcover::search(&client, &url, token, q).await,
            "anilist" => anilist::search(&client, &url, token, q).await,
            _ => Err(Failure::Invalid),
        }
    }

    pub(crate) async fn detail(
        &self,
        owner: &str,
        provider: &str,
        id: i64,
        edition: Option<i64>,
    ) -> Result<Record, Failure> {
        let (url, token) = self.credentials(owner, provider)?;
        let client = client()?;
        match provider {
            "metron" => metron::detail(&client, &url, token, id, edition).await,
            "hardcover" => hardcover::detail(&client, &url, token, id, edition).await,
            "anilist" => anilist::detail(&client, &url, token, id, edition).await,
            _ => Err(Failure::Invalid),
        }
    }
}
