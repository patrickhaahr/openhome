# API guidance

- Keep HTTP handlers thin and domain logic in `src/services/`.
- Training reads: read `../docs/training-context.md`; the API owns dates, units, source resolution, freshness and coverage.
- NOOP ingestion: read `../docs/noop/PUSH_PROTOCOL.md` and `../docs/noop/DATA_MODEL.md`. NOOP keeps its own database, migrations and bearer token. Back it up whole (receiver state, health rows, batch acknowledgements, staged replacements) from a stopped API or with SQLite's online backup.
- Use SQLx compile-time macros for the main database and runtime queries for NOOP and the Food database: the macros only check `DATABASE_URL`. After changing checked queries, run `just api-sqlx-prepare`.
- The Food database (`food.db`, ADR 0013) is rebuildable reference data; nothing a user creates belongs in it. Name nutrient values by the keys and units in `services/nutrition/parameters.rs`; null is unknown, never zero.
- Anything logged copies the values it depends on when it is logged (ADR 0012): past Meal Logs and Nutrition Days never read the live Food database, Products or Supplements, and Meals hold references, never values. Protein powder is a Product, never a Supplement.
- A day is the Copenhagen calendar day (`training::calendar`).
- Talk to a third-party service only through its adapter, following ADR 0027. Tests and the preview use loopback stand-ins, never the live service.
- Parse identifiers such as Card Codes at the boundary into types (`CardCode::parse`).
- PATCH: an absent field keeps its value and an explicit `null` clears a nullable field (`services::patch`). Map unique violations to conflicts.
