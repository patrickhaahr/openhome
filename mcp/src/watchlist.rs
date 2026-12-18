use super::patch::Patch;
use crate::OpenHomeTools;
use reqwest::Method;
use rmcp::schemars;
use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Movie,
    Series,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddWatchlistEntryRequest {
    /// Stable Household User ID from `household_users`. Omission returns clarification, never a guessed owner.
    pub owner_id: Option<String>,
    #[schemars(
        description = "Add a movie or whole series. Record individual episodes after adding the series."
    )]
    pub kind: MediaKind,
    #[schemars(
        description = "Title, 1-500 characters. With `tmdb_id` the stored title comes from TMDB instead."
    )]
    pub title: String,
    /// Unique intended addition ID, 1-128 characters. Reuse identical arguments and ID after an uncertain response.
    pub request_id: String,
    #[schemars(
        description = "TMDB ID of the movie or series from `search_watchlist_titles`. Omit for a manual plan without metadata."
    )]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<i64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchWatchlistTitlesRequest {
    #[schemars(description = "Movie or whole series; searched separately on TMDB.")]
    pub kind: MediaKind,
    #[schemars(description = "Title to search for, 1-200 characters without control characters.")]
    pub query: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WatchlistEntryRequest {
    /// Explicit stable Household User ID; must own `entry_id`.
    pub owner_id: String,
    /// Stable Watchlist Entry ID from `watchlist_entries` or `add_watchlist_entry`.
    pub entry_id: String,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum WatchStatus {
    Planned,
    Watching,
    Completed,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WatchlistEntriesRequest {
    /// Omit for all owners, or use a stable ID from `household_users`.
    pub owner_id: Option<String>,
    /// Omit for all statuses, or filter planned/watching/completed.
    pub status: Option<WatchStatus>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateWatchlistEntryRequest {
    /// Explicit Household User ID; must own `entry_id`.
    #[serde(skip_serializing)]
    pub owner_id: String,
    /// Stable entry ID from `watchlist_entries` or `add_watchlist_entry`.
    #[serde(skip_serializing)]
    pub entry_id: String,
    /// Omit to preserve. Completing records today unless a date is supplied; leaving completed clears it. Cannot be null.
    #[serde(default, skip_serializing_if = "Patch::missing")]
    pub status: Patch<WatchStatus>,
    /// Explicit YYYY-MM-DD correction; omission preserves the original added date. Cannot be null.
    #[serde(default, skip_serializing_if = "Patch::missing")]
    pub date_added: Patch<String>,
    /// Explicit YYYY-MM-DD correction for completed entries, no earlier than `date_added`. Omit to preserve; null only valid outside completed.
    #[serde(default, skip_serializing_if = "Patch::missing")]
    pub completion_date: Patch<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Viewer {
    owner_id: String,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct RecordWatch {
    #[serde(skip_serializing)]
    owner_id: String,
    #[serde(skip_serializing)]
    entry_id: String,
    season: u16,
    #[schemars(range(min = 1))]
    episode: u16,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct LinkTitle {
    #[serde(skip_serializing)]
    owner_id: String,
    #[serde(skip_serializing)]
    entry_id: String,
    #[serde(rename = "tmdb_id")]
    tmdb: i64,
}

#[derive(Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImdbImport {
    #[serde(skip_serializing)]
    owner_id: String,
    csv: String,
    apply: bool,
}

#[tool_router(router = watchlist_router, vis = "pub(crate)")]
impl OpenHomeTools {
    #[tool(
        description = "List household-visible Watchlist Entries with optional owner_id and planned/watching/completed status filters. Returns {items: [...]} with stable IDs, media kind, title, personal status, date added and completion date. Use household_users to discover owners with empty lists. Does not infer viewing history.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn watchlist_entries(
        &self,
        Parameters(request): Parameters<WatchlistEntriesRequest>,
    ) -> CallToolResult {
        self.api.query(&["watchlist", "entries"], &request).await
    }

    #[tool(
        description = "Search TMDB for movies or whole series by title and return {items: [...]} of candidates with tmdb_id, kind, title, overview, poster_path and release_date (at most 20). Pick the candidate that matches the user's request, asking when several fit; never choose by title alone when ambiguous. Pass its tmdb_id to add_watchlist_entry. A TMDB outage returns tmdb_unavailable; manual plans still work.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn search_watchlist_titles(
        &self,
        Parameters(request): Parameters<SearchWatchlistTitlesRequest>,
    ) -> CallToolResult {
        self.api.query(&["watchlist", "search"], &request).await
    }

    #[tool(
        description = "Add a movie or whole-series plan for an explicit owner_id discovered with household_users. Pass tmdb_id from search_watchlist_titles to store TMDB's title, overview, poster and release date; omit it for a manual plan with the given title and no metadata. Missing owner returns one clarification question with choices and writes nothing. Generate a unique request_id per intention; reuse identical arguments and ID after an uncertain response. Accepted retries return replayed=true; changed arguments conflict. New entries start planned and can sync to Trakt when linked.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn add_watchlist_entry(
        &self,
        Parameters(request): Parameters<AddWatchlistEntryRequest>,
    ) -> CallToolResult {
        self.api
            .request(Method::POST, &["watchlist", "entries"], &request)
            .await
    }

    #[tool(
        description = "Read one household-visible Watchlist Entry by explicit stable owner_id and entry_id. A mismatched or removed destination is a tool error. Read after an uncertain removal before deciding to retry.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn watchlist_entry(
        &self,
        Parameters(request): Parameters<WatchlistEntryRequest>,
    ) -> CallToolResult {
        self.api
            .get(&crate::entry_path(
                &request.owner_id,
                "watchlist",
                &request.entry_id,
            ))
            .await
    }

    #[tool(
        description = "Correct a Watchlist Entry's personal status/dates by explicit owner_id and entry_id. Omitted fields are preserved. Completing records today in Europe/Copenhagen unless completion_date is supplied; leaving completed clears it. Dates must be real YYYY-MM-DD and completion cannot precede addition. Use record_watchlist_episode for individual watches. A completed series never creates episode watches. Movie completions can sync to Trakt. After an uncertain response, read the entry before retrying.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn update_watchlist_entry(
        &self,
        Parameters(request): Parameters<UpdateWatchlistEntryRequest>,
    ) -> CallToolResult {
        self.api
            .request(
                Method::PATCH,
                &crate::entry_path(&request.owner_id, "watchlist", &request.entry_id),
                &request,
            )
            .await
    }

    #[tool(
        description = "Permanently remove one Watchlist Entry by explicit owner_id and entry_id. This removes local episode records and may remove a linked Trakt plan. It never erases Trakt watch history. Returns deleted=true only after Axum confirms removal; missing or mismatched destinations are tool errors. Read after an uncertain response. Old addition retries cannot recreate the removed entry.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn delete_watchlist_entry(
        &self,
        Parameters(request): Parameters<WatchlistEntryRequest>,
    ) -> CallToolResult {
        self.api
            .delete(&crate::entry_path(
                &request.owner_id,
                "watchlist",
                &request.entry_id,
            ))
            .await
    }

    #[tool(
        description = "Attach a selected TMDB result to an existing manual Watchlist Entry. Use the same kind and tmdb_id from search_watchlist_titles. Check watchlist_entries first to avoid duplicates. This replaces the title and metadata while preserving progress. It may make that progress eligible for Trakt sync.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn link_watchlist_title(
        &self,
        Parameters(request): Parameters<LinkTitle>,
    ) -> CallToolResult {
        self.api
            .request(
                Method::POST,
                &[
                    "household-users",
                    &request.owner_id,
                    "watchlist",
                    "entries",
                    &request.entry_id,
                    "metadata",
                ],
                &request,
            )
            .await
    }

    #[tool(
        description = "Read explicit episode watches and Trakt conflicts for one owner. Match each items[].entry_id to watchlist_entries. Treat a conflict as unresolved until the owner reviews it in Dashboard Settings → Integrations.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn watchlist_tracking(&self, Parameters(request): Parameters<Viewer>) -> CallToolResult {
        self.api
            .get(&[
                "household-users",
                &request.owner_id,
                "watchlist",
                "tracking",
            ])
            .await
    }

    #[tool(
        description = "Read the owner's Trakt sync state and last_success. A saved change alone does not confirm delivery. For account setup and conflict resolution use Dashboard Settings → Integrations. Never ask for credentials.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn watchlist_sync(&self, Parameters(request): Parameters<Viewer>) -> CallToolResult {
        self.api
            .get(&["household-users", &request.owner_id, "watchlist", "sync"])
            .await
    }

    #[tool(
        description = "Record one explicitly watched episode on a series by owner_id and entry_id. Season 0 specials stay local. Repeating the same season and episode is safe. Never infer earlier episodes or completion. Connected titles may sync to Trakt.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn record_watchlist_episode(
        &self,
        Parameters(request): Parameters<RecordWatch>,
    ) -> CallToolResult {
        self.api
            .request(
                Method::POST,
                &[
                    "household-users",
                    &request.owner_id,
                    "watchlist",
                    "entries",
                    &request.entry_id,
                    "episodes",
                ],
                &request,
            )
            .await
    }

    #[tool(
        description = "Preview an owner's IMDb Watchlist CSV export with apply=false. Supply UTF-8 CSV text including Const, Title and Title Type headers, up to 500 rows and 1 MiB. Review matches, duplicates and skips. On confirmation resend the identical CSV within 15 minutes with apply=true to add matched plans. Plans can sync to Trakt. IMDb has no live sync here.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn import_imdb_watchlist(
        &self,
        Parameters(request): Parameters<ImdbImport>,
    ) -> CallToolResult {
        let post = self
            .api
            .prepare(
                Method::POST,
                &["household-users", &request.owner_id, "watchlist", "imdb"],
            )
            .map(|builder| {
                builder
                    .timeout(std::time::Duration::from_secs(90))
                    .json(&request)
            });
        crate::OpenHomeApi::send(post, false).await
    }
}
