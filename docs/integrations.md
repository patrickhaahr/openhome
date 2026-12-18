# Connect a household member’s accounts

Open **Settings → Integrations**, select your name and enter your private
verification code. Use a private browser for sign-in on a shared device.
Confirm the provider account before approving. Lock Settings when you finish.
The verification session expires after 15 minutes. After five incorrect codes in five minutes, further failures trigger
a rate limit. A valid code still works.

| Provider | What you can do | What you need |
| --- | --- | --- |
| Trakt | Sync Watchlist plans, watched movies and individual episodes | OAuth login |
| AniList | Search and sync manga chapters and light novel volumes | Tracker permission and OAuth or a provisioned token |
| Hardcover | Search books and editions and sync reading progress | [Personal API token](https://hardcover.app/account/api) |
| Metron | Look up comic issues and credits | [API token](https://github.com/Metron-Project/metron/blob/master/api/README.md) |
| IMDb | Preview and import a Watchlist CSV | [Export a list](https://help.imdb.com/article/imdb/track-movies-tv/faq-for-the-list-feature/GNQMN47VZSE7KW38) |
| Goodreads | Import a library CSV | [Library export](https://help.goodreads.com/s/article/000001100) |
| CMRO | Consult an external reading order | [Reading order website](https://marvelreading.com/) |

## One-time setup for the administrator

1. Serve the Dashboard over HTTPS at one stable origin. Keep the API private.
   Set `DASHBOARD_ORIGIN=https://home.example.org` in the Dashboard environment.
   Use your exact origin, including any nonstandard port, without a trailing slash.
   Exclude callback query strings, cookies, authorization headers and request
   bodies from proxy and application logs.
2. Get the IDs from `household_users`. Generate a separate random code for
   each member on a trusted machine. Deliver the first line privately to that
   member. Store only the second line in the member file, keyed by their ID.
   Use at least 32 random visible ASCII characters. Never use a PIN.

   ```sh
   python3 -c 'import hashlib,secrets; code=secrets.token_urlsafe(32); print(code); print(hashlib.sha256(code.encode()).hexdigest())'
   ```

3. Generate an independent encryption key with `openssl rand -base64 32`.
   Create two JSON files outside the checkout, database and public assets.
   Use a secret manager or a private directory readable only by the API
   service. Back up the key separately from the database. Set these API
   environment variables to absolute paths.

   | Variable | File contents |
   | --- | --- |
   | `INTEGRATIONS_MEMBERS_FILE` | `{"household-user-id":"sha256-hex-digest"}` |
   | `INTEGRATIONS_KEY_FILE` | `["base64-encoded-key"]` |

4. For browser sign-in, register only the providers you intend to use.
   For [Trakt](https://trakt.tv/oauth/applications), register the exact redirect
   `https://home.example.org/settings/integrations/callback/trakt`.
   Obtain permission under [AniList’s tracker terms](https://anilist.gitbook.io/anilist-apiv2-docs/docs/guide/terms-of-use)
   before setting `ANILIST_TRACKER_APPROVED=true`. Register the
   [AniList authorization code client](https://github.com/AniList/docs/blob/master/docs/guide/auth/authorization-code.md)
   with `https://home.example.org/settings/integrations/callback/anilist`.
   Replace the example origin throughout. Set `INTEGRATIONS_OAUTH_FILE` to
   the path of a third private JSON file. Omit unused providers.

   ```json
   {
     "origin": "https://home.example.org",
     "trakt": {"client_id": "client-id", "client_secret": "client-secret"},
     "anilist": {"client_id": "numeric-id-as-string", "client_secret": "client-secret"}
   }
   ```

5. Set `TMDB_READ_ACCESS_TOKEN` on the API for title search, enrichment and
   [IMDb ID matching](https://developer.themoviedb.org/docs/finding-data).
   Existing [reading credentials](reading.md) still work. Set
   `METRON_API_TOKEN` only if you intend to share that catalog credential
   with the household. Members can instead supply their own Metron token.
6. Restart services after changing environment variables. Member sign-in,
   token replacement and disconnect then work without restarting. On NixOS,
   keep secrets out of the Nix store. The standard module runs services as
   `openhome` and shares an environment file. Treat this service account
   as trusted and put only paths and public settings in configuration.

## Manage access

Use **Test connection** to verify access. **Sync now** schedules a check
subject to provider limits. Check the last success and resolve differences
in Settings. Disconnect stops automatic sync and removes the saved personal
credential. It preserves local history and any separately provisioned
catalog access. Revoke authorization at the provider to invalidate its token.
Sign in again when requested. OpenHome refreshes expiring Trakt access tokens
and saves the new grant.

Replacing a member’s digest invalidates their sessions. Removing the digest also blocks use of saved credentials. Disconnect first to erase those credentials. To rotate the
AES-256-GCM key, put the new key first and retain the old key as the second
array element. OpenHome re-encrypts credentials when read. Open each member’s
integration status and verify every account before retiring old keys.
Keep the matching keys for any retained database backups.

The Dashboard and MCP share household editing access. A member who opts in
allows changes to their local lists from either client to reach that account.
Anyone with household editing access can make those changes. Account management
and conflict choices require member verification. Never give Hermes a token
or verification code.

## Track movies and shows

In **Lists → Watch**, choose a member and search TMDB. Link manual titles to
an exact match before syncing. For IMDb, preview the exported CSV and check
the matches before importing. A preview lasts 15 minutes. Use the same UTF-8
file for both steps, up to 500 rows and 1 MiB. Unmatched and unsupported rows
stay out of the Watchlist. IMDb and Goodreads are imports only.

When you connect, existing TMDB-linked plans, completed movies and recorded
episodes can go to Trakt on the first poll. OpenHome checks the
[Trakt lists and watch history](https://trakt.docs.apiary.io/reference/sync)
every 15 minutes while the API runs. Record the exact season and episode
in the Dashboard or with `record_watchlist_episode`. Season zero stays local for
specials. Completing a series locally never invents watches. An ended or
canceled series needs confirmed coverage of its aired regular episodes for
automatic completion. A returning series stays in progress. Viewing progress
means recorded episodes and movie completion. Playback timestamps and
rewatch counts stay with the player.

Removing a linked local plan can remove it from Trakt’s watchlist. OpenHome
never deletes Trakt watch history. Review remote removals and uncertain
writes before retrying. Check both accounts before resolving a difference.
A remote edit between the last check and the write can still race a local
edit. Titles without a TMDB ID stay local or in their original service.
