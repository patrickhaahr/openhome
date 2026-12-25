# Blood port guidance

A side-by-side port of OpenHome to [Blood](https://github.com/anomalyco/blood) 0.0.23. The Rust and TypeScript sources stay the behaviour reference; nothing here is deployed. [The comparison](COMPARISON.md) holds the measurements, the parts that are not ported and the known differences.

- `just blood-test [PATH|-k TEXT]` runs tests, `just blood-check` is the gate, `just blood-parity [PATH]` lists source tests without a Blood counterpart.
- `just blood-api` builds the API server for a release into `build`: it records which functions a run on an empty database uses and links them side by side, which saves memory. `blood build api` is enough for everything else.
- `just blood-dashboard` builds the Dashboard server and what its panel needs into `build/dashboard`. Start `openhome-dashboard` there with `OPENHOME_API_URL` and `API_KEY`; `DASHBOARD_BIND_ADDR` moves it from `0.0.0.0:3000`.
- Look up APIs instead of guessing: `blood map --sig 'std.text.*'`, `blood show --docs NAME`, `blood guide TOPIC`.
- Refresh embedded files with `just blood-embed` after changing `api/*migrations/` or the Dashboard's demo snapshot.

## Layout

`api/<area>/` holds one namespace per feature area. `dates` is the worked example; copy its shape.

| Namespace | Holds |
|---|---|
| `web` | `Failure`, `USER_AGENT`, request parsing (`body`, `strict_query`, `param`, `text`, `day`, `supplied`), `add_routes` and `add_route`, `RequireKey`, `Gzip`, `Unrouted`, and the server that every binary shares: `Desk` hires workers when a request finds none at rest and lets them go after ten idle seconds, `with_workers` forks the reactor and whoever the desk hires, `serve` runs one of them, `stop_on_signal` ends them |
| `db` | query wrappers that fail with `web.Failure`, `write` transactions, `Noop` and `Food` databases, migrations |
| `calendar` | `Day` and `Moment` (JSON, order, Copenhagen day and wall clock), `today()` |
| `photo` (its own package) | `Encoder`: JPEG and PNG to upright sRGB AVIF, scaled to one or more long sides, one at a time; `native.c` loads libavif when the first photo needs it |
| `memory` (its own package) | keeps a server small: `share_heaps_without_huge_pages` once at the start, `give_back` before a thread rests, for its stack and what the heaps no longer use |
| `sockets` (its own package) | `Lan` (UDP to a broadcast address) and `Local` (Unix sockets), which `std.sys.Net` cannot open; native symbols `connect`, `setsockopt`, `socket` |
| `bluez` | Bluetooth LE through the BlueZ D-Bus service: `Bus`, `Peripheral`, `Channel`; tests play a device with `bluez.Radio.Fake` |
| `markup` | `tokens`, `visible_text` and `collapsed` for pages and synopses that upstreams send; Blood's own `html` package decodes entities and writes pages |
| `openhome` | the API server: `Settings`, `DotEnv`, its layers and at most 32 workers, `Jobs` |
| `cli` (its own package) | the `openhome` command: `Command` parses, `request` maps it to one API call, `main` prints |
| `mcp` (its own package) | the MCP adapter: one `Tool` table per area, `Tool.call` turns a tool into one API request, `check` refuses arguments in the Rust adapter's words, `Session` and `Refusal` hold the protocol; `Adapter` keeps connections and streams on the reactor, `Answers` calls the API on workers. Ported tests need the API, so they live in `api/adapter` |
| `dashboard` (its own package) | what the Dashboard works out and asks the API for, one `dashboard.<area>` namespace each, on the API's own types (`backlight.Selection`, `calendar.Day`). Its server has two pages, `site` (the house at `/`) and `connection`; `gateway` passes on the API routes that the house may use, `pictures` and `integrations` relay the rest |
| `panel` (its own package, in `dashboard/`) | the Dashboard itself, one house drawn and run in the browser as `surface.wasm`; see [Browser panel](#browser-panel) |
| `gates` (its own package) | the repository checks `comments`, `doc-links` and `file-size`; `host` holds the checkout's files and `git` |
| `app` (`api/testkit`) | test machine, request helpers, upstream mock, kept logs |

## Tests

- A ported test keeps its source name with underscores as spaces, so parity can match it. Assert everything the source asserts.
- Everything only tests use, fixtures for other areas included, lives in files that end in `_tests.blood`.
- Inline Rust tests go in the area's own namespace; HTTP tests go in `<area>.routes_tests`, because test helpers share names with the namespace they sit in.
- Compose exactly the layers a test needs:

```blood
test "removed dates are gone" {
    provide { app.Machine, sql.sqlite.Open(app.MAIN, trusted: true), dates.Dates.Routes, web.RequireKey(app.KEY) } {
        let reply = app.get("/api/important-dates/missing")
        assert reply.status == 404
        assert reply.json("") == app.json(r#"{"error":"Important Date not found","status":404}"#)
    }
}
```

- `app.Machine` pins the time to `app.NOW` (sleeping only moves the clock), numbers random bytes, keeps files in memory with migrated databases on them, answers `http.Client` through `app.Upstream` and keeps logs for `app.Logs.lines()`.
- `app.Upstream.mount(app.Mock { path: .Some("/x"), json: .Some(".."), body: "..", times: .Some(1) })`: the first match wins, unmatched requests get 404, `times` is verified when the test ends.
- `reply.json("a/0/b")` is canonical JSON to compare with `app.json(..)`; `text`, `int`, `num`, `flag` fail the test on another type; `len` counts.
- A test that touches the NOOP database wraps an outer `provide { app.Machine, sql.sqlite.Open(app.NOOP, trusted: true), db.Noop.Current }` around the main one, and seeds it with `provide { db.OnNoop } { .. }`.
- Dashboard tests provide `dashboard.tests.Upstreamed` with `OpenHome.Live(dashboard.tests.openhome())` to mock the API's answers, or `dashboard.tests.InProcess` over the API's own `Routes` layers to ask the real one.
- A test may fail, so `option.get()?` and `call()?` unwrap in tests.
- Write a signature with a typed hole (`?0: ReturnType`) for code that is not ported yet: only tests that reach the hole are refused.

## Code

- An area is plain functions with `needs`, plus one `X.Routes(config)` layer over `http.App`: `routes` forwards then calls `web.add_routes`, or `web.add_route` for a route with its own policy; `handle` calls `respond`, which matches `(req.method(), req.route_pattern())` and returns `.None` for other areas.
- Configuration for an optional integration is `Option<Config>`; a missing one answers 503 with the source's message.
- Expected failures are `web.Failure` values. `failure.or_taken("..")` turns a unique violation into a 409; `web.coded(status, code, message)` adds a machine-readable code; anything unexpected is `.Internal(detail)`, logged and hidden.
- One reactor holds the connections and `web.Desk` passes each request to the worker that rested last, so a slow upstream holds up only its own request and memory follows how many requests overlap. Routes added past `web.add_route` run on the reactor and hold up everyone.
- Every worker builds its own `X.Routes(config)`, so state that outlives a request (caches, schedules) lives in a `pub shareable service` whose `.Live` layer holds `std.sync.Shared<std.sync.Mutex<State>>`. Never keep the lock across an upstream request.
- A background job is one function that makes a single pass, logs its own failures and returns the nanoseconds until the next pass. `openhome.Jobs` owns the loops and cancels them when the workers have drained: that aborts HTTP requests but not `std.sys.Clock.sleep`, so a pass that sleeps between items checks `std.tasks.scope_cancelled()`.
- Readers that need the same refresh share it through `std.sync.SingleFlight` (`weather` is the example).
- Devices in the home get `http.ClientFetch(HOME_NETWORK)`, everything else `http.Client.Live`, which refuses `http://` and private addresses. Links people paste go through `wishlist.Shops`, which allows `http://` but never a private address. `Backend` leaves out `std.sys.Env`: only the main thread may read the environment.
- Several upstream requests at once: `http.Client.execute_all(requests, 0)`. Read-write database work: `db.write({ tx => provide { sql.InTx(tx) } { .. } })?`.
- An enum stored as text gets `sql.Param`, `sql.ToVal` and `sql.FromVal` in one line each through `db.word` and `db.from_word`.
- Every connection has its own schema, page cache and prepared statements. `db.bound_page_caches` keeps the cache at 250 KiB instead of 8 MiB, and only the main database gets more than two readers.
- The server opens its own databases with `trusted: true`. Without it bsqlite reads each file in full at every start, 1.5 s for 570 MB.
- Time, randomness, files, processes and sockets come only from `std.sys.*` services, so tests can replace them.

## Browser panel

The Dashboard is a house in cross-section under the real sky of Copenhagen; each room is one area. `panel.Home` holds everything, `panel.on` is the one transition function, `panel.draw` draws every frame, `surface` exports both to `dashboard/web/page.js`.

| Part | Holds |
|---|---|
| `panel.<area>` (`weather`, `travel`, `server`, ..) | one room: its state, `Ask` with the `letter` it sends, `Msg`, `needs` (what to read and how often), `hear`, `on`, `draw`. A new room is wired into `asks`, `home` and `draw`, and its API routes into `dashboard.gateway.ROUTES` |
| `panel.mail` | `Mail` keeps one open request per `Ask` and repeats reads, `Feed` is a read value (fresh, stale or missing), `Deed` a change on its way, `Frames` gives each picture a slot while a room wants it |
| `panel.kit` | paper, letters, buttons, sheets, charts and icons for the rooms |
| `panel.heaven`, `panel.garden`, `panel.house` | the picture: sky and light by the real sun and moon, land and season, the rooms' walls and furniture |
| `panel.pen`, `panel.type` | shapes as marks for one shader, and the width of every letter of the fonts |

- The panel touches neither the network nor the page. Its `Outbox` names the requests to send, the pictures to load and the words to speak; `page.js` acts on it and answers with a `PageWord` as JSON.
- `page.js` runs Blood's own browser host with `render.js` in place of its renderer: the household's iPad has no WebGPU. A mark's shape travels in the flags of a `TriInst` (`pen.blood`, `shaders.js`).
- Text gets its size from `panel.type`, because the browser measures every letter as 7 points ([anomalyco/blood#2814](https://github.com/anomalyco/blood/issues/2814)): write with `kit.say` and `kit.paragraph`.
- Every View function is compiled again for each message type, so all rooms draw a `ui.View<panel.Msg>`.
- Texts of a node are painted before its triangles; words that belong on top stand in a nested `stack`.
- Only a button's label names it for screen readers. A picture that can be pressed gets `kit.glass` over it.
- A press goes only to the topmost control. Something that is dragged gets a clear `rect` with `on_drag` on top, and `v.decorative()` when buttons beneath it already do the same (`panel.chess` is the example).
- A named spring that needs more than 4 s to settle, which 0 to 1 does with a `duration` above 2.7, silently runs in 0.25 s.
- Test a room through `panel.tests.Screen`: open the room, answer its requests, press what the page shows. Nodes that fade in become controls after the first frame, and controls outside the visible part of a sheet do not exist.
- `cmds.after` cannot be cancelled, so the house has a single `Tick` and works out what is due from the time.
- `ui` compiles C sources, which find headers only in the compiler's own prefix: `compiler.nix` builds that prefix for `BLOOD_CC`. The release archive lacks the scripts that host a panel, so `browser-host.nix` takes them from Blood's Git tag.

## Traps in Blood 0.0.23

- Arithmetic, indexing and narrowing trap, and a trap ends the server: bound request data first, use `get_view` and checked operations.
- `"""` needs a line break after the opening quotes; `r#".."#` does not interpolate; `$` is `$$`, also in `sql".."`; `"${1.0}"` prints `1.0`.
- `catch` arms name the error type (`web.Failure.NotFound(_)`).
- A closure can be stored only as a `fn(T) -> R` and only if it captures nothing. Closures cannot name a failure type and use the services visible where they are written, so `provide` goes inside `db.write`'s closure.
- `try` wraps one failure type unless its target is an `Option`; `(try f()) is .Ok(x)` tests a failing call in a condition; a `match` whose first arm is a bare `.None` needs a typed `let`.
- A closure that crosses into a worker cannot capture `sql.Db`. A function with `needs { sql.Db }` may run in a `fork`; a helper that takes the closure needs `@inline` and exactly one call site, and cannot pass the closure on. `?` cannot leave a `fork`: keep the `Result` in a `std.tasks.Task<_, std.tasks.NoError>` and read it with `join_ok` (`web.with_workers` is the example).
- A long `needs` list is a `pub bundle Name = { .. }` of services, which `needs { Name }` accepts.
- A layer operation cannot return a view of layer state; clone it. A `bundle` cannot pass arguments to its members.
- `all { .. }` can fail to compile (`UseUninit`) with three or more arms or large arguments; use `scope` with one `fork` per task. A recursive function that forks itself fails to link (`bad_callback`).
- `all { .. }` does not guarantee which arm starts first. Linear values (tasks, watchers) are consumed on every path; a `for` loop cannot consume them.
- One `provide` cannot hold two independent layers of the same service (`ambiguous_provider`); nest a second `provide`. The inner layer wins without a warning: `http.Client.Live` inside `http.ClientFetch(HOME_NETWORK)` refuses `http://` again. `app.Machine` counts as an unrouted `http.App`, so a stack over `web.Unrouted` goes in the inner `provide`.
- Only `main` and a `test` may provide a layer that holds state, such as `app.Upstream.Mock`; helpers ask for it with `needs`.
- A package that provides a layer over an `extern service` needs `ffi` itself, except in `main` and tests; that is why `photo` and `sockets` own their layers.
- `blood build` makes a release build; `--dev` makes the fast one.
- A route conflict answers every test request with 500 and no log line. Three causes: a `Routes` layer stacked on an app that already has those routes (start inner stacks from `web.Unrouted`), two names for one position (`{id}` beside `{list_id}/items/{id}`), and two routes with one id in `add_with_plan` (use `b.len().to_u32()`).
- `blood check` can say `ok` while the test build refuses code: only a test run with `refused=0` proves an area.
- A slice `text[a..b]` passed to a function whose result is kept fails with `view_escapes`, and a struct literal of borrowed parameters with `moved_read_param`; pass a `.clone()`.
- `priv fn Type.method` and methods of a `priv struct` resolve only in their file; a free `priv fn` is visible in its namespace.
- Calls take no labelled arguments and parameter defaults cannot call functions: pass a struct with default fields.
- A layer operation or a layer's `defer` cannot call a generic function (`layer_step`); wrap it in a non-generic one.
- `Option.map` closures need `{ move x => .. }`. `??` needs a plain value on its right, not another `Option`.
- Bind `"$error"` and other interpolated strings to a local before passing them to `std.Log`.
- `INSERT .. VALUES ((SELECT ..), ..)` fails at run time: write `INSERT .. SELECT`. bsqlite never uses an index for `IN (..)`: on a large table join `WITH k (key) AS MATERIALIZED (SELECT value FROM json_each($list))` instead, and write `CROSS JOIN` to keep the join order (`meal_logs.load` is the example).
- A missing `std.FieldPatch` member fails to decode unless the field has `= .Unchanged`.
- `match` has no range patterns, `std.Uuid` no `std.Json`, `str` no `.bytes()` (`std.bytes.of_str`), and `std.url.push_query` adds no `&`.
- `namespace` is a keyword; string constants cannot be match patterns (use guards); `"""` strings process escapes.
- A slice (`[T]`) has `any`, `all` and `find_index` but no `map`; take `Vec<T>` when you need `map`.
- Tuples compare with `==` but have no `.cmp`; chain `a.x.cmp(b.x).then(a.y.cmp(b.y))`.
- bsqlite has no `WITH RECURSIVE`, `json_group_array`, `json_group_object` or `ORDER BY` inside an aggregate; build those lists in code.
- `Val` does not turn an integer column into `f64`; use `CAST(x AS REAL)` where SQLite may hold an integer.
- `DROP COLUMN` fails while a trigger names the table; `ON CONFLICT DO UPDATE SET rowid = (SELECT ..)` fails at run time.
- `@std.Json(flatten)` refuses enums and `Option`. A tuple variant that holds a struct encodes as `{"V":{"0":..}}`: use a struct variant. Tuples have no `std.Json`.
- `http.ParamValue` accepts `movie` and `Movie` unless each variant has a `name`; `http.Query` reads `1` and `0` as booleans.
- `/assets/*file` takes the rest of a path, still percent-encoded, as `http.serve_file` expects it. `{param}` never matches an empty segment, `%2F`, a control character or a trailing dot or space, so such a request is answered before the area sees it; `http.RoutePolicy { encoding: .Encoded }` hands the segment over undecoded. `RoutePolicy { max_body: .. }` lifts the server's body limit for one route.
- `..base` moves the fields it takes: write `..base.clone()` to keep `base`. `a ?? b` on borrowed fields fails with `view_escapes`.
- A `priv layer` cannot be provided from another file, a shareable layer cannot need a service that is not shareable (so `http.WorkerPool` cannot serve handlers that need `sql.Db`), and a parameter named like a function hides it.
- A `linear struct` of your own cannot be shared with a `fork`, not even its channels: put them in a `shareable service` layer. A layer's `let` and `defer` call only free functions with places as arguments (`defer clear(move queue)`), and a `provide` around an `@inline` helper that takes closures belongs one function further out.
- A task in a loop must be joined: keep its handle and replace it when its successor starts (`web.with_workers`). A `fork` copies captured numbers but borrows an enum, so a loop variable of an enum type is refused.
- A closure over a field inside a `fork`'s closure is refused; give the task its own method. A closure called from several branches can fail with `UseUninit`; return a list instead.
- `Semaphore.acquire_timeout` waits in real time, and sleeping on the pinned clock returns at once: a test of a queue needs `std.sys.Clock.Live` or a scaled clock.
- A run with refused code or a failed assertion in a forked task can hang: start it with `timeout`.
- `None` encodes as `null`; `@std.Json(omit_empty: true)` leaves it out. Missing `Option` fields decode as `.None`.
- `std.cli` also owns the namespace `cli`, so a free function there named like one of its own (`run`) is ambiguous. `default_missing` accepts only `--wait=N`, not `--wait N`.
- `Fs.stat` does not follow links: call `Fs.resolve` first.
