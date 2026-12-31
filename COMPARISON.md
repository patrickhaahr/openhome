# OpenHome in Blood, compared with Rust, React and Kotlin

Measured on 25 and 26 December 2026 with Blood 0.0.23, on an AMD Ryzen 9 9950X3D whose desktop stayed in use. All data is synthetic. A number is the median of alternating runs, with the lowest and highest in brackets.

## Verdict

OpenHome works in Blood from the database to the phone. Every test of the API, the CLI, the MCP adapter, the repository checks and the Android app is ported and passes, and after the same writes both API servers hold the same rows. Blood builds an API release 6 times faster from nothing and 23 times faster after an edit, answers single requests about as fast as the Rust server does today, and uses one set of types from the API to the browser and the phone. A tuned Rust build would answer faster. The API server starts with as much memory as the Rust one and needs less from the first requests on.

It should not replace the current stack. Blood is pre-alpha, its cryptography is unaudited, and a new release can break yesterday's code. The phone app stands on React Native, so it is 7 times as large as the Kotlin app, takes 4 times the memory and opens a third of a second later. The Dashboard has a design of its own, a house drawn by Blood's UI engine with a room for each area. It runs in ordinary browsers and in a Chromium 106 limited to what the digital photo frame's browser offers, but nobody has tried it on the frame itself. The six improvements to the current code further down are worth more today.

## What is ported

| Part | Source tests ported | Not ported |
|---|---|---|
| API | 764 of 764 | – |
| CLI | 50 of 50 | nested `help` commands, proxy support |
| MCP adapter | 52 of 52 | the stateless 2026-07-28 protocol, an early event before an answer |
| Repository checks | 23 of 23 | – |
| Dashboard | 193 of 413 | 220 tests that render React pages. The 13 pages are drawn anew, and 257 tests of its own cover them; [what they leave out](DIFFERENCES.md) |
| Android app | 69 of 69 | –. The tests press, type and swipe on the real pages, but in a test program and not on a device; [what differs](DIFFERENCES.md) |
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
| Dashboard server: start, memory at the start and after a visit to all 13 pages | 107 ms (100–153), 100, 160 MiB | 2 ms (1–2), 6, 12 MiB | 7 |
| `/server` as the first page: state visible, buttons work | 73 ms (68–91), 123 ms (115–141) | 191 ms (189–200), 203 ms (191–220) | 7 |
| `/server` again: buttons work | 71 ms (65–89) | 162 ms (159–167) | 7 |
| Program sent for the first page, for all 13 | 1,215, 4,823 KB | 1,599, 1,659 KB | 7 |

No request failed in any run. The answers were compared apart from the timing: of 272 reads 263 are identical and 9 differ in the framework's wording; of 918 writes 825 are identical, 81 differ in the framework's wording, 10 differ in [known ways](DIFFERENCES.md) and 2 are not ported. After the writes all rows of the three databases are the same.

### The phone app

The app is a library for ARM processors that draws Android's own views through [blood-native](https://github.com/erkamyaman/blood-native) 0.2.1, React Native and Expo. A part in Kotlin keeps the records and the sealed key, rings the rest alarm and delivers changes while the app is closed. Both apps ran as release builds, compiled ahead of time, on an x86-64 emulator with Android 15 and the same invented home with 18 Workouts and 35 Exercises. The emulator translates Blood's ARM code, so a phone will show other numbers, and nobody has measured one.

| | Kotlin | Blood | Runs |
|---|---|---|---|
| Cold start until the page stands still | 791 ms (758–921) | 1,140 ms (1,066–1,190) | 7 |
| Memory after the start, after scrolling | 43, 49 MB | 188, 212 MB | 3 |
| Late frames while the Library scrolls | 18 % (16–20) | 26 % (25–26) | 3 |
| Package | 2.3 MB | 17.1 MB, 0.9 of them the app's own code | 1 |
| Release build from nothing | 49 s (49–51) | 83 s (79–84) | 3 |
| Release build after one edited line | 13.0 s (11.8–15.8) | 6.7 s (6.0–7.1) | 9 |
| The 69 tests | about 40 min on an emulator | 11 s, together with 34 of its own | 1 |

[ADR 0015](https://github.com/patrickhaahr/openhome/blob/f878b31e0819a5444448f80ece8bb655805c5d62/docs/adr/0015-native-kotlin-mobile-replacement.md) replaced an Expo app by native Kotlin for a better feel on Android. This app goes back to Expo, and the table speaks for that decision.

### Where the differences come from

- **Eight clients: not the language.** SQLite counts its memory behind one lock for the whole process, unless it is built with `SQLITE_DEFAULT_MEMSTATUS=0`. [SQLite recommends that option](https://www.sqlite.org/compile.html#recommended_compile_time_options), nixpkgs leaves it out. The same Rust server with only this option changed answers 4,148 reads per second (3,753–4,227), the slowest 1 % in 30 ms; with the SQLite of `cargo build` and without the lock it answers 5,796 (5,663–6,083), more than Blood. Blood is limited by its four readers per database; with eight it answered 7,190 (7,077–7,466) before its memory was limited. Rust with more connections was not tried.
- **Single reads: Rust can be faster.** The plain `cargo build` links the SQLite that `libsqlite3-sys` brings and needs 138 ms (135–139) for all reads. Optimised for speed instead of size and without the lock, it needs 113 ms (108–135). In the Nix build the lock costs 14 of the 184 ms; where the rest goes was not looked into. Blood brings its own engine, written in Blood, and compiles for AVX2 where Rust runs on any x86-64. That engine is slowest at looking up many index entries: 60 days of nutrition take 26 ms, Rust 21.
- **One day of meal logs** takes 0.4 ms instead of 2 because of the query. `sqlx::query!` checks one fixed text, so it says `(?1 IS NULL OR m.id = ?1)`, and SQLite reads every portion ever logged. Blood's `sql".."` contains only the conditions that apply and is still checked against the types.
- **Memory.** The first version grew from 33 to 150 MiB, three times as much as Rust, and this report blamed the page caches. They were the smaller part. Requests went round all 32 workers, and each one kept a heap and a stack of its own; pages of 2 MiB and caches of up to 8 MiB per connection added to it. Now a request goes to the worker that rested last, all threads share two heaps on small pages, a connection caches 250 KiB, and a thread hands back its stack and what the heaps no longer use before it rests. libavif is loaded with the first photo. `just blood-api` records which functions a run uses and links them side by side: 4 MiB less at the start, 1 MiB later. All of it costs about 6 % of the reads per second with 8 clients.
- **Builds.** Rust compiles 397 packages with link-time optimisation in one unit, for a small binary. Blood compiles 26 and brings its standard library compiled. Recording the order of the functions for a release adds 25 s.
- **Tests.** Only 16 of Blood's 57 seconds run tests. The rest builds the test programs again, also when nothing changed, because it remembers results only for tests without a database.
- **The pages.** The React server sends each page already drawn and loads the code of the others when they are opened. The house comes as one module, 1,476 KB compressed, which draws its first picture in the browser: the first page takes longer, over a slow network by more, and every other room opens without another download. The React server sends its files uncompressed; compressed they would be 355 KB for the first page and 1,258 KB for all 13.

## What Blood gave

- **One set of types.** The Dashboard and the phone app read the API's answers with the API's own types, such as `adguard.Protection` and `calendar.Day`, on the server, in the browser and on the phone. Renaming two fields of `adguard.Protection` stopped the build in `dashboard/adguard/adguard.blood`. The TypeScript Dashboard describes the same answers a second time in zod schemas and the Kotlin app a third time in data classes, where a mismatch shows only at run time.
- **Tests without machinery.** Time, randomness, network, files and Bluetooth are services that a test replaces. No API test opens a port or writes a file, and all but six run on a clock that moves only when the code under test sleeps. The tests of the phone app use its real pages against the real API in one program, which turns 40 minutes on an emulator into 11 seconds.
- **Mistakes the compiler refused:** a background task nobody waited for, a worker thread that read the environment, a package that used a capability it had not asked for, native code outside its package, and a database handle in a shared service.
- **One tool** builds, tests, formats, lints, profiles and manages packages.

## What it cost

- OpenHome needs things Blood lacks. AVIF, UDP broadcasts and local sockets need C code or native symbols, an AdGuard with a self-signed certificate cannot be used, and SQL has no `WITH RECURSIVE` or `json_group_array`.
- The compiler has bugs. Some correct code fails to compile or link, and a failure in a forked task can hang a test run. [The guide](AGENTS.md) lists 44 traps.
- Moving from 0.0.22 to 0.0.23 met three changed APIs, and the browser began to cut off text that it had squeezed in before.
- Moving from 0.0.23 to 0.0.28 met one language rule that split two servers from their libraries, and three changes that no compiler reports: a missing `std.FieldPatch` member no longer fails, letter sizes reach the browser in 64ths instead of 16ths, and empty fields show their label. Tests caught the first; only reading the release's source and looking at the house caught the others.
- The build cache of this checkout grew to 29 GB in two days, and every further checkout keeps its own. `blood cache prune --max-gb 5` shrinks it.
- There is as much code as before: 255,000 tokens for the API, CLI and MCP adapter without tests, in Rust 256,000. It takes 23,000 lines instead of 37,000 because the lines are longer. The Dashboard grew from 247,000 tokens to 326,000 because every wall, tree and cloud is drawn in code, and the phone app from 71,000 to 104,000, 8,000 of them for its two drawn rooms.
- The browser toolkit draws and animates quickly, but it paints on a canvas and leaves much of a page to its user. The house brings its own WebGL 1 renderer because Blood's needs WebGPU, which many browsers lack, and its own letter widths, finger scrolling, walk with Tab and the arrow keys, addresses and text for screen readers: 2,100 lines of JavaScript and CSS and several of its Blood packages.
- The phone app needs React Native, Expo and 727 lines of Kotlin for what Blood cannot reach. Its tests passed while five things were wrong on the emulator: a field showed an older number again, keys stayed switched off for screen readers, the page behind a question could be read aloud, a page did not scroll when the drag began on a number, and the last line hid under the keyboard. All five are mended, and four of them have a test now.

## What the port found in the current code

These can be fixed in Rust, React and Kotlin without Blood:

1. Build the API's SQLite with `SQLITE_DEFAULT_MEMSTATUS=0`: 3.4 times the reads with eight clients.
2. The meal log queries in `api/src/services/nutrition/meal_logs/read.rs` read every portion ever logged for each request, so they slow down as the log grows.
3. The Dashboard sends 1.2 MB for a page that would be 0.36 MB compressed.
4. The MCP adapter drops a running call on SIGTERM, and 32 seconds after 200 clients had gone it still held 196 of their connections.
5. The Android remote names its home key “TV TV Home” to a screen reader: the key's label in `mobile/app/src/main/java/com/patrickhaahr/openhome/ui/home/TvRemoteScreen.kt` already begins with “TV”.
6. The Android app delivers changes with WorkManager 2.11.0, which retries without a network on Android 15. On the emulator OpenHome was away for the first try and back 20 s after the app was left. Seven minutes later the change had still not arrived: every retry failed at once and moved the next one 30 s further away. It arrived after another app had been opened. With 2.12.0, one changed line in `mobile/gradle/libs.versions.toml`, it arrived after 27 s; the device tests were not repeated with it. [The release notes](https://developer.android.com/jetpack/androidx/releases/work) name the repairs under 2.11.1 and 2.11.2.

## Not verified

- The production machine. All numbers are from x86-64. The ARM build succeeds with `just nix-check`, but it was not run.
- Bluetooth, the BF700 scale and D-Bus with real devices. Their code is tested against a simulated radio.
- The house on the digital photo frame and with a screen reader. Every room was drawn in Chromium 106 without WebGL 2, and taps, scrolling, dragging and typing worked there, but on a fast computer. How fast it is on the frame is only an estimate, from a processor slowed 30 times and the instruction counts of the shaders: 0.08 to 0.15 s for a step of scrolling and about 2 s of drawing for the first picture. In WebKit 17.4 and 27.2 on Linux, the engine of Safari, every room was drawn, and taps, typing, dragging and the keyboard were tried in 17.4; swipes of a finger were tried in Chromium only. Over a plain `http://` address of a home network, where browsers switch off what needs a secure address, the house opened and saved a change in all three. Posters from TMDB, map tiles from OpenStreetMap and covers from Hardcover and AniList were loaded from the real servers; a cover from Metron and the sign-ins at AniList and Trakt were not reached, and the tests and the synthetic API stand in for them.
- The phone app on a real phone and on Android before 15, with a screen reader, how its vibrations feel, and an API Key that the phone can no longer open. On the emulator a change made without Wi-Fi arrived once after Wi-Fi came back, without opening the app, also after it had been killed and after a restart of the phone. The rest alarm rang 1 ms after its time with the screen off.
- Any use in production.
