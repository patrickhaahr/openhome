# Known differences from the current programs

The port keeps the behaviour of the current programs where a test or a comparison of live answers showed it. These differences are known and left as they are; "Rust" is what the current program does.

**Everywhere.** Error texts of the web framework differ. A 401 on a wrong method lacks `allow`. At most 32 requests run at once; with more than 512 in progress the server answers 503 with `Retry-After: 1`. Route IDs and meal photo addresses need UUIDs with hyphens. A path part with `%2F`, a control character or a trailing dot or space never reaches its route. Upstream answers are capped at 8 MiB. Times outside about 1677 to 2262 are refused or treated as missing, and Copenhagen offsets before 1980 are simplified.

**NOOP push.** Bodies over 8 MiB + 128 KiB get a plain 413 before the token is checked. Unknown members with half a surrogate pair give 422. Zero padding after gzip is accepted.

**Binder.** Money saturates at the largest `i64`, and a price above 9 × 10¹⁶ dollars counts as missing. Numbers keep the digits of the catalogue.

**Photos and route loops.** Colour profiles that consist only of lookup tables are refused. The limit is 67 megapixels instead of about 89. AVIF files differ slightly in size. The loop queue is polled every 10 ms and is not first in, first out.

**Waiting for an upstream.** While one album or the departures of one stop are fetched, Rust holds up the readers of every album or stop. The port holds up only the readers of that one, and they share its failure.

**Foods.** Spreadsheet cells with a date format read as numbers instead of being refused. The workbook is held in memory.

**Home.** One pass every 3 s probes the pending hosts in turn. `ADGUARD_INSECURE_TLS=true` is refused at the start. AdGuard, the infrared bridge and SwitchBot are called without following redirects; Rust follows up to ten.

**Fitness.** Days are limited to the years 1 to 9999. BF700 body composition is passed on as it is stored, unchecked.

**Wishlists.** The 8 s limit does not interrupt a DNS lookup that hangs. Shops with only an IPv6 address cannot be read.

**Watchlist and reading.** In a CSV file `"a"tail` keeps its quotes, and a quote left open in the last field is refused. IMDb previews are stored in another shape, so a Rust preview from the last 15 minutes gets 409. A cancelled sync pass saves no outcome.

**Backlight and scale.** A command wakes the bedtime routine at once. The check for idling takes up to 2 s. The path of the D-Bus socket is fixed.

**Meals and nutrition.** Photo bodies between 15 and 17 MiB get the message about the photo's size instead of the framework's 413. `estimates: null` has another message, and the midnight after 9999-12-31 has no plus sign. Sums can differ after the 15th digit.

**MCP adapter.** Answers are sent whole, so there is no early event, a call cannot be resumed, and a cancelled call runs to its end. At most 16 calls run at once. Clients that know only the [stateless 2026-07-28 protocol](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning.md) fail; others fall back to a handshake.

**CLI.** Numbers print as the API sent them (`1.50`). Help has another layout.

**Repository checks.** Only ASCII spaces are trimmed. The repository root comes from git in the current folder.

**Dashboard.** An answer must fit the API's types where zod was lenient. An infrared discovery that fails is one failure for both remotes. `connect` without a token is refused before the API is asked. A demo day that does not exist stays unchanged where TypeScript throws. Chess positions need all six parts, and illegal moves are refused where TypeScript plays any move. The house gives up on an unanswered request after 45 s. Covers of books come through its server, because Hardcover and Metron let no other site's canvas use their pictures.

The house leaves out these parts of the current pages: the CSV imports from Goodreads and IMDb, correcting a title's details by hand, the choice between a flat map and 3D buildings, and photo places outside the slideshow. A draft does not survive a reload of the page. A link opens a room and its tab, but not one day, album or exercise. The themes of a chess puzzle are a hint. It needs WebGL and WebAssembly SIMD. Where the browser lacks WebGL 2, as on the digital photo frame, the picture stands still.

**Phone app.** It installs beside the Kotlin app under its own name and downloads the history again. It runs on 64-bit ARM only. When Android ends the app, an open correction, a half-filled form and the open page are lost; the active Workout stays. A Backlight effect that it does not know makes the whole status unreadable. A screen reader does not announce a new notice by itself. The sets of a finished Workout are numbered by their place.

The port also keeps some bugs of the original on purpose, so that both can be compared:

- An empty `og:image` suggests the page's own address, and an invalid `og:title` or `og:image` hides a valid `twitter:` one.
- A backlight routine pass during a slow command saves the target again and then restarts it.
- `scripts/comments.py` takes `/// <reference` in TypeScript and directives inside JSX braces for comments, and an escaped line break in a template literal shifts later line numbers.
