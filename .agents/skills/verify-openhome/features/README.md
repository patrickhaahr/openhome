# OpenHome verification map

The maintained source for verifying OpenHome's user-facing behaviour on the synthetic stack. Read this index, then use the matching feature file as the recipe.

## Baseline preconditions

- A run started by this checkout's `scripts/up.sh`, with `scripts/doctor.sh` printing `OK`.
- Seed Household Users are Alex, Robin and Sam. Look up their IDs with `mcp.sh call household_users '{}'`; IDs change on every launch.
- Data is in memory and resets on relaunch, so restart rather than undo mutations.

## Driving conventions

- Hermes paths go through `scripts/mcp.sh`. Read-backs use curl against `$API_URL` with `$API_KEY`. Dashboard paths use the T3 Code preview tools on `$DASHBOARD_URL`'s port.
- Prefer accessible names from `preview_snapshot` over coordinates.
- Use titles and request IDs that start with `Verify` / `verify-<run id>` so proof is unambiguous against seed data.

## Proof and skip reporting

- Capture each tool response, an independent read-back, and a Dashboard snapshot or screenshot when the feature has a Dashboard view.
- Record the feature and entry point with each artifact under `$EVIDENCE_DIR/<feature>/`.
- Report an entry point you couldn't drive, with the unmet precondition. Don't report it as verified through another path.

## Feature entry contract

Each feature file has an H1, one paragraph, then exactly four H2s in order: `Sub-features`, `How to get to it (user POV)`, `Driving it with verify-openhome`, `Gotchas`.

## Features

- [Host power](./host-power.md) through the Server page and CLI.
- [Wishlist](./wishlist.md): wishes through Hermes and the Dashboard Wish view.
- [Reading lists](./reading.md) covers ordered issues, progress and loopback provider sync.
- [Integrations](./integrations.md) covers verified member access, OAuth and Watchlist sync.
- [Important Dates](./important-dates.md): dates through Hermes and the Dashboard Dates view.
- [Meal logging](./meal-logging.md): Food search and meal logs through Hermes, the Dashboard Food page.
- [Binder](./binder.md): Card Code search and adding cards to a Household User's Binder through Hermes against the OPTCG loopback stand-in. The catalogue, Binder Entry, Dashboard Binder page and Binder Entry edit and removal slices are driveable so far.

## Planned: Binder (epic #285)

`binder.md` covers card search and Binder Entries, `binder-values.md` Card and Binder Values, `binder-turn.md` dragging and tapping pages, and `binder-prices.md` the daily price refresh and Price History, with the loopback OPTCG and ECB stand-ins in the preview example (`api/examples/dashboard_preview/binder.rs`, `ecb.rs`). Later Binder tickets extend it. Never point the preview at the live OPTCG service (one volunteer's server) or the live ECB file.
