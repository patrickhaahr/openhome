# MCP guidance

- Each tool forwards one authenticated API request and passes the result through unchanged (ADRs 0002, 0005 and 0020). Validation, defaults, owner resolution, deduplication and day arithmetic belong in Axum: add or change the API endpoint first, then the tool.
- Tools that add take a `request_id` that Axum deduplicates; owners and tags are always explicit arguments, never guessed.
- Annotate reads read-only, additions non-destructive and idempotent, and corrections and removals destructive and idempotent. `tests/contract.rs` pins every tool's name and annotations.
- Keep `src/instructions.rs`, the global instructions Hermes reads, in step with the API behaviour it describes.
- Training tools stay read-only; read `../docs/training-context.md` before changing them.
- Put each tool group in its feature module as a `#[tool_router]` impl, register it in `OpenHomeTools::new`, and give it one integration-test file in `tests/`.
