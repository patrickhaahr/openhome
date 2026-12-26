# OpenHome in Blood, compared with Rust and React

Measured on 25 and 26 December 2026 with Blood 0.0.23, on an AMD Ryzen 9 9950X3D whose desktop stayed in use. All data is synthetic. A number is the median of alternating runs, with the lowest and highest in brackets.

## Verdict

The whole backend works in Blood: every test of the API, the CLI, the MCP adapter and the repository checks is ported and passes, and after the same writes both API servers hold the same rows. Blood builds a release 6 times faster from nothing and 23 times faster after an edit, answers single requests about as fast as the Rust server does today, and uses one set of types from the API to the browser. A tuned Rust build would answer faster. It starts with as much memory as the Rust server and needs less from the first requests on.

It should not replace the current stack. Blood is pre-alpha, its cryptography is unaudited, a new release can break yesterday's code, and the whole Android app would have to be rewritten. The Dashboard has a design of its own, a house drawn by Blood's UI engine with a room for each area. It runs in ordinary browsers and in a Chromium 106 limited to what the digital photo frame's browser offers, but nobody has tried it on the frame itself. The four improvements to the current code further down are worth more today.

## What is ported

| Part | Source tests ported | Not ported |
|---|---|---|
| API | 764 of 764 | – |
| CLI | 50 of 50 | nested `help` commands, proxy support |
| MCP adapter | 52 of 52 | the stateless 2026-07-28 protocol, an early event before an answer |
| Repository checks | 23 of 23 | – |
| Dashboard | 193 of 413 | 220 tests that render React pages. The 13 pages are drawn anew, and 257 tests of its own cover them; [what they leave out](#known-differences-from-the-current-programs) |
| Android app | 0 of 69 | all of it: every test drives its screens on a device |
| ESP32 firmware, TV code | – | Blood has no target for them |

## Measurements

"Rust" is the API as `nix build .#openhome-api` builds it for x86-64, except in the build and size rows, which use `cargo`. "Reads" are the 162 different `GET` requests that succeed on a database with a year of meals.

| | Rust, React | Blood | Runs |
|---|---|---|---|
| API release build from nothing | 106 s (104–111) | 18 s (18–19) | 5 |
| API release build after one edited line | 75.7 s (74.8–76.0) | 3.3 s (3.3–3.9) | 5 |
| Type check after one edited line | 2.5 s (2.5–2.6) | 0.2 s (0.2–0.5) | 5 |
| 12 product tests after one edited line | 4.7 s (4.7–5.1) | 4.1 s (4.1–4.7) | 7 |
| All tests in `api/` | 65 s (65–66), 764 tests | 57 s (57–59), 885 tests: the same 764, 49 of the MCP adapter's and 72 of its own | 5 |
| Binaries: API, MCP adapter, CLI | 22.3, 5.6, 3.1 MB | 14.9, 3.4, 2.6 MB | 1 |
| Packages: API, MCP adapter, Dashboard | 397, 401, 640 | 26 in all, every one from Blood itself, and libavif | – |
| API start | 16 ms (15–19) | 17 ms (16–24); 34 ms the first time, when it switches the databases to WAL | 11 |
| API memory at the start, after 162, 1,800 and 21,000 reads | 19, 37, 44, 50 MiB | 20, 34, 34, 35 MiB | 2 |
| API memory right after 6 s with 8 clients, 13 s later | 64, 64 MiB | 48, 37 MiB | 1 |
| All 162 reads, one after another | 184 ms (181–198) | 144 ms (142–146) | 5 |
| Median read | 0.15 ms (0.14–0.16) | 0.09 ms (0.09–0.10) | 5 |
| Reads per second with 8 clients | 1,111 (1,043–1,142) | 4,342 (4,062–4,432) | 5 |
| Slowest 1 % with 8 clients | 113 ms (104–124) | 35 ms (35–39) | 5 |
| MCP adapter: start, idle memory | 2.5 ms (2.2–8.5), 8.9 MiB | 0.5 ms (0.4–3.6), 5.8 MiB | 11 |
| 230 MCP tool calls, each side with its own API | 261 ms | 273 ms | 1 |
| Dashboard server: start, memory at the start and after a visit to all 13 pages | 118 ms (100–127), 101, 167 MiB | 2 ms (1–2), 6, 12 MiB | 7 |
| `/server` as the first page: state visible, buttons work | 70 ms (68–72), 117 ms (116–123) | 201 ms (182–202), 202 ms (194–204) | 7 |
| `/server` again: buttons work | 83 ms (70–84) | 174 ms (163–183) | 7 |
| Program sent for the first page, for all 13 | 1,214, 4,820 KB | 1,587, 1,634 KB | 7 |

No request failed in any run. The answers were compared apart from the timing: of 272 reads 263 are identical and 9 differ in the framework's wording; of 918 writes 825 are identical, 81 differ in the framework's wording, 10 differ in the ways listed below and 2 are not ported. After the writes all rows of the three databases are the same.

### Where the differences come from

- **Eight clients: not the language.** SQLite counts its memory behind one lock for the whole process, unless it is built with `SQLITE_DEFAULT_MEMSTATUS=0`. [SQLite recommends that option](https://www.sqlite.org/compile.html#recommended_compile_time_options), nixpkgs leaves it out. The same Rust server with only this option changed answers 4,148 reads per second (3,753–4,227), the slowest 1 % in 30 ms; with the SQLite of `cargo build` and without the lock it answers 5,796 (5,663–6,083), more than Blood. Blood is limited by its four readers per database; with eight it answered 7,190 (7,077–7,466) before its memory was limited. Rust with more connections was not tried.
- **Single reads: Rust can be faster.** The plain `cargo build` links the SQLite that `libsqlite3-sys` brings and needs 138 ms (135–139) for all reads. Optimised for speed instead of size and without the lock, it needs 113 ms (108–135). In the Nix build the lock costs 14 of the 184 ms; where the rest goes was not looked into. Blood brings its own engine, written in Blood, and compiles for AVX2 where Rust runs on any x86-64. That engine is slowest at looking up many index entries: 60 days of nutrition take 26 ms, Rust 21.
- **One day of meal logs** takes 0.4 ms instead of 2 because of the query. `sqlx::query!` checks one fixed text, so it says `(?1 IS NULL OR m.id = ?1)`, and SQLite reads every portion ever logged. Blood's `sql".."` contains only the conditions that apply and is still checked against the types.
- **Memory.** The first version grew from 33 to 150 MiB, three times as much as Rust, and this report blamed the page caches. They were the smaller part. Requests went round all 32 workers, and each one kept a heap and a stack of its own; pages of 2 MiB and caches of up to 8 MiB per connection added to it. Now a request goes to the worker that rested last, all threads share two heaps on small pages, a connection caches 250 KiB, and a thread hands back its stack and what the heaps no longer use before it rests. libavif is loaded with the first photo. `just blood-api` records which functions a run uses and links them side by side: 4 MiB less at the start, 1 MiB later. All of it costs about 6 % of the reads per second with 8 clients.
- **Builds.** Rust compiles 397 packages with link-time optimisation in one unit, for a small binary. Blood compiles 26 and brings its standard library compiled. Recording the order of the functions for a release adds 25 s.
- **Tests.** Only 16 of Blood's 57 seconds run tests. The rest builds the test programs again, also when nothing changed, because it remembers results only for tests without a database.
- **The pages.** The React server sends each page already drawn and loads the code of the others when they are opened. The house comes as one module, 1,468 KB compressed, which draws its first picture in the browser: the first page takes longer, over a slow network by more, and every other room opens without another download. The React server sends its files uncompressed; compressed they would be 355 KB for the first page and 1,257 KB for all 13.

## What Blood gave

- **One set of types.** The Dashboard reads the API's answers with the API's own types, such as `adguard.Protection` and `calendar.Day`, on its server and in the browser. Renaming two fields of `adguard.Protection` stopped the build in `dashboard/adguard/adguard.blood`. The TypeScript Dashboard describes the same answers a second time in zod schemas, where a mismatch shows only at run time.
- **Tests without machinery.** Time, randomness, network, files and Bluetooth are services that a test replaces. No API test opens a port or writes a file, and all but six run on a clock that moves only when the code under test sleeps.
- **Mistakes the compiler refused:** a background task nobody waited for, a worker thread that read the environment, a package that used a capability it had not asked for, native code outside its package, and a database handle in a shared service.
- **One tool** builds, tests, formats, lints, profiles and manages packages.

## What it cost

- OpenHome needs things Blood lacks. AVIF, UDP broadcasts and local sockets need C code or native symbols, an AdGuard with a self-signed certificate cannot be used, and SQL has no `WITH RECURSIVE` or `json_group_array`.
- The compiler has bugs. Some correct code fails to compile or link, and a failure in a forked task can hang a test run. [The guide](AGENTS.md) lists 44 traps.
- Moving from 0.0.22 to 0.0.23 met three changed APIs, and the browser began to cut off text that it had squeezed in before.
- There is as much code as before: 255,000 tokens for the API, CLI and MCP adapter without tests, in Rust 256,000. It takes 23,000 lines instead of 37,000 because the lines are longer. The Dashboard grew from 247,000 tokens to 318,000 because every wall, tree and cloud is drawn in code.
- The browser toolkit draws and animates quickly, but it paints on a canvas and leaves much of a page to its user. The house brings its own WebGL 1 renderer because Blood's needs WebGPU, which many browsers lack, and its own letter widths, finger scrolling, walk with Tab and the arrow keys, addresses and text for screen readers: 2,100 lines of JavaScript and CSS and several of its Blood packages.

## What the port found in the current code

These can be fixed in Rust and React without Blood:

1. Build the API's SQLite with `SQLITE_DEFAULT_MEMSTATUS=0`: 3.4 times the reads with eight clients.
2. The meal log queries in `api/src/services/nutrition/meal_logs/read.rs` read every portion ever logged for each request, so they slow down as the log grows.
3. The Dashboard sends 1.2 MB for a page that would be 0.36 MB compressed.
4. The MCP adapter drops a running call on SIGTERM, and 32 seconds after 200 clients had gone it still held 196 of their connections.

## Known differences from the current programs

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

The port also keeps some bugs of the original on purpose, so that both can be compared:

- An empty `og:image` suggests the page's own address, and an invalid `og:title` or `og:image` hides a valid `twitter:` one.
- A backlight routine pass during a slow command saves the target again and then restarts it.
- `scripts/comments.py` takes `/// <reference` in TypeScript and directives inside JSX braces for comments, and an escaped line break in a template literal shifts later line numbers.

## Not verified

- The production machine. All numbers are from x86-64; an ARM build of the port was not tried.
- Bluetooth, the BF700 scale and D-Bus with real devices. Their code is tested against a simulated radio.
- The house on the digital photo frame and with a screen reader. Every room was drawn in Chromium 106 without WebGL 2, and taps, scrolling, dragging and typing worked there, but on a fast computer. How fast it is on the frame is only an estimate, from a processor slowed 30 times and the instruction counts of the shaders: 0.08 to 0.15 s for a step of scrolling and about 2 s of drawing for the first picture. In WebKit 17.4 and 27.2 on Linux, the engine of Safari, every room was drawn, and taps, typing, dragging and the keyboard were tried in 17.4; swipes of a finger were tried in Chromium only. Over a plain `http://` address of a home network, where browsers switch off what needs a secure address, the house opened and saved a change in all three. Posters from TMDB, map tiles from OpenStreetMap and covers from Hardcover and AniList were loaded from the real servers; a cover from Metron and the sign-ins at AniList and Trakt were not reached, and the tests and the synthetic API stand in for them.
- `just nix-check`, and any use in production.
