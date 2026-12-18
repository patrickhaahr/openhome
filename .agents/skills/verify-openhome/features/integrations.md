# Integrations

Prove that only the verified member can link accounts and that Trakt exchanges exact plans and watches while the Dashboard is closed.

## Sub-features

- Member verification, lock, consent, provider tests and disconnect
- AniList and Trakt browser authorization and Hardcover and Metron tokens
- IMDb Watchlist preview and exact TMDB matching
- Movie watches, episode history and series completion

## How to get to it (user POV)

Open **Settings → Integrations**, choose Alex, verify and sign in to Trakt. Under **Lists → Watch**, choose a series and log one episode. Use **IMDb CSV** to preview a Watchlist export.

## Driving it with verify-openhome

1. Read the selected synthetic member’s code from `$RUN_DIR/fixtures/codes` by Household User ID. Use it only in the verification field. Check that the wrong member cannot unlock. Verify the right member. Start recording after verification.
2. Approve the synthetic consent screen. Test the connection and request sync. Use `fixture-hardcover` and `fixture-metron` for direct tokens. A token starting with `invalid` should fail. Lock Settings and confirm the member must verify again.
3. Find the loopback origin after `Reading fixture` in the stack log. GET `/fixture/trakt/account` at that origin. With the browser closed, call `record_watchlist_episode` through MCP twice for the same series and episode. Check for one new episode and one write. PUT a different complete array of `episodes` as triples of show TMDB ID, season and episode. Confirm the new watches through `watchlist_tracking`. Keep previous watches in that array.
4. Put a movie ID in `movies` to simulate a plan. Move it to `watched` to simulate completion. Read the change with `watchlist_entries`. Complete a different local movie and check the loopback account. Complete a series locally and confirm no watches were invented.
5. Call `import_imdb_watchlist` with `apply=false` and a CSV containing `Const,Title,Title Type` and `tt1234567,The Dark Knight,Movie`. Repeat with `apply=true`. Preview again and check for a duplicate.
6. Disconnect, confirm local history, and reconnect. Verify the write counter stops changing after convergence. Never put verification codes, cookies, tokens or OAuth URLs into evidence.

## Gotchas

The preview uses a single synthetic OAuth account per provider. OAuth must return to the same localhost origin used for verification. The Trakt fixture refreshes a short first grant. Only Arcane has complete ended-show coverage in the fixture. The preview polls every few seconds.
