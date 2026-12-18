mod catalog;

use crate::{OpenHomeTools, patch::Patch};
use reqwest::Method;
use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, schemars, tool, tool_router,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Reader {
    owner_id: String,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct LibraryQuery {
    #[serde(skip_serializing)]
    owner_id: String,
    #[serde(rename(serialize = "q"))]
    query: Option<String>,
    status: Option<Status>,
    entry_id: Option<String>,
    next_up: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct CreateList {
    #[serde(skip_serializing)]
    owner_id: String,
    name: String,
    request_id: String,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct SetOrder {
    #[serde(skip_serializing)]
    owner_id: String,
    #[serde(skip_serializing)]
    list_id: String,
    expected_entry_ids: Vec<String>,
    entry_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Format {
    Comic,
    Book,
    Novel,
    LightNovel,
    Manga,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Unit {
    Issue,
    Page,
    Chapter,
    Volume,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Status {
    Planning,
    Reading,
    Complete,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddEntry {
    #[serde(skip_serializing)]
    owner_id: String,
    title: String,
    format: Format,
    unit: Unit,
    request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    progress: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    total: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    list_id: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct UpdateProgress {
    #[serde(skip_serializing)]
    owner_id: String,
    #[serde(skip_serializing)]
    entry_id: String,
    revision: i64,
    status: Status,
    progress: i64,
    #[serde(default, skip_serializing_if = "Patch::missing")]
    total: Patch<i64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Chapters {
    owner_id: String,
    entry_id: String,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct SetChapter {
    #[serde(skip_serializing)]
    owner_id: String,
    #[serde(skip_serializing)]
    entry_id: String,
    #[schemars(range(min = 0))]
    revision: i64,
    #[schemars(range(min = 1, max = 2_147_483_647))]
    chapter: i32,
    completed: bool,
}

fn chapter_path<'a>(owner: &'a str, entry: &'a str) -> [&'a str; 6] {
    [
        "household-users",
        owner,
        "reading",
        "entries",
        entry,
        "chapters",
    ]
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct GoodreadsImport {
    #[serde(skip_serializing)]
    owner_id: String,
    csv: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct MetronSearch {
    owner_id: String,
    query: String,
}

#[tool_router(router = reading_router, vis = "pub(crate)")]
impl OpenHomeTools {
    #[tool(
        description = "Read an explicit Household User's library with progress, unit, total, revision and metadata. Filter entries by query (title, author, series or ISBN), entry_id, status (reading for current works) or next_up=true (first unfinished entry per list). Lists always include their full ordered entry_ids and next_id. Use search_reading_catalog for external results.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn reading_library(
        &self,
        Parameters(reader): Parameters<LibraryQuery>,
    ) -> CallToolResult {
        self.api
            .query(&["household-users", &reader.owner_id, "reading"], &reader)
            .await
    }

    #[tool(
        description = "Create an empty named reading list for an explicit owner. Use a unique request_id per creation and retry with identical arguments if the result is uncertain. Use add_reading_entry or set_reading_order to populate it.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn create_reading_list(
        &self,
        Parameters(request): Parameters<CreateList>,
    ) -> CallToolResult {
        self.api
            .request(
                Method::POST,
                &["household-users", &request.owner_id, "reading", "lists"],
                &request,
            )
            .await
    }

    #[tool(
        description = "Replace the entire membership and order of one reading list. Copy entry_ids from reading_library into expected_entry_ids, then provide every desired entry_id in order, including unchanged entries. Omitting an entry removes it from this list only. An empty array clears the list. Re-read after an uncertain result.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn set_reading_order(&self, Parameters(request): Parameters<SetOrder>) -> CallToolResult {
        self.api
            .request(
                Method::PUT,
                &[
                    "household-users",
                    &request.owner_id,
                    "reading",
                    "lists",
                    &request.list_id,
                ],
                &request,
            )
            .await
    }

    #[tool(
        description = "Add a manual reading entry, optionally appending it to list_id. For comics supply the series title, year and literal issue string (e.g. 40.1 or Annual 1). Default status is planning with zero progress. Omit unknown totals. Use a unique request_id per addition and retry with identical arguments after an uncertain response.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn add_reading_entry(&self, Parameters(request): Parameters<AddEntry>) -> CallToolResult {
        self.api
            .request(
                Method::POST,
                &["household-users", &request.owner_id, "reading", "entries"],
                &request,
            )
            .await
    }

    #[tool(
        description = "Set or correct one entry's absolute progress and status. For individual chapter marks use set_reading_chapter. Send the latest revision from reading_library. Omit total to keep it or supply null for unknown. Only correct totals on manual or Goodreads entries. Planning requires zero progress. Linked entries may sync to an external account. Mark a whole work complete only when explicitly finished, never because a custom list ended. Re-read on conflict or uncertain result.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn update_reading_progress(
        &self,
        Parameters(request): Parameters<UpdateProgress>,
    ) -> CallToolResult {
        self.api
            .request(
                Method::PATCH,
                &crate::entry_path(&request.owner_id, "reading", &request.entry_id),
                &request,
            )
            .await
    }

    #[tool(
        description = "Read a saved work's local chapter marks, including for page-tracked books. Returns completed chapter numbers, completed_count, next_chapter (first gap), total if known and a separate chapter revision for set_reading_chapter.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn reading_chapters(&self, Parameters(input): Parameters<Chapters>) -> CallToolResult {
        self.api
            .get(&chapter_path(&input.owner_id, &input.entry_id))
            .await
    }

    #[tool(
        description = "Mark one positive chapter number complete (completed=true) or undo it (false). Use the revision from reading_chapters or the last chapter change. Retry unchanged after an uncertain result. On conflict re-read marks before deciding. Never changes other chapters, page or provider progress, or whole-work status.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn set_reading_chapter(
        &self,
        Parameters(input): Parameters<SetChapter>,
    ) -> CallToolResult {
        self.api
            .request(
                Method::PUT,
                &chapter_path(&input.owner_id, &input.entry_id),
                &input,
            )
            .await
    }

    #[tool(
        description = "Read provider availability, last sync and conflicts for an explicit owner. AniList and Hardcover support opt-in two-way sync where authorized. Metron offers lookup only. Goodreads uses CSV import. CMRO is link-only at https://marvelreading.com/. Manage consent and resolve conflicts in the Dashboard. For edition_mismatch, confirm and align editions before comparing page counts. Never request credentials.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn reading_connections(&self, Parameters(reader): Parameters<Reader>) -> CallToolResult {
        self.api
            .get(&[
                "household-users",
                &reader.owner_id,
                "reading",
                "connections",
            ])
            .await
    }

    #[tool(
        description = "Import a user-supplied Goodreads library export as CSV text including the header for an explicit owner. Returns added and skipped counts. Repeated imports preserve existing progress.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn import_goodreads(
        &self,
        Parameters(request): Parameters<GoodreadsImport>,
    ) -> CallToolResult {
        self.api
            .request(
                Method::POST,
                &["household-users", &request.owner_id, "reading", "goodreads"],
                &request,
            )
            .await
    }

    #[tool(
        description = "Look up comic issues on Metron by series title for manual entry. Use search_reading_catalog with provider metron for stable IDs, details and apply_reading_result.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn search_metron(&self, Parameters(request): Parameters<MetronSearch>) -> CallToolResult {
        self.api
            .query(
                &["household-users", &request.owner_id, "reading", "metron"],
                &[("q", &request.query)],
            )
            .await
    }
}
