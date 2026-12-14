# Lichess puzzles

OpenHome works without a Lichess account. The API requests [the daily puzzle and the next puzzle](https://lichess.org/api#tag/puzzles) from `GET /api/puzzle/daily` and `GET /api/puzzle/next`. It replays `game.pgn`, stores `puzzle.solution` as UCI moves and returns the position, ID, rating and themes. The daily puzzle is cached until the UTC date changes. The last 32 on-demand positions stay in memory. Requests are serialized and a 429 starts a one-minute cooldown.

For personalized practice, supply a [personal access token](https://lichess.org/account/oauth/token/create) with `puzzle:read` as `LICHESS_TOKEN` to the API service alone. Keep it in an encrypted secret. Daily puzzles stay public. Revoke the token on Lichess to disconnect the account.

For optional rated sessions, also grant `puzzle:write` and set `LICHESS_RATED=true` on the API. Anyone using the shared dashboard can start a rated session on that account. Practice is the default when Chess opens. The server submits one result to `POST /api/puzzle/batch/mix?nb=0` for the first wrong legal move, a reveal, or a completed correct line. It sends a single `solutions` entry with the provider ID, win flag and rated flag. A matching round confirms the result. Unconfirmed submissions are never retried automatically. Illegal moves, skipping and ending a session do not submit results.
