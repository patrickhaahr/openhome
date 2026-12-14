# TV-local OpenHome client

`client.js` runs with the TV's Node 8.12. It connects to the Axum API through verified HTTPS,
using the Pi's private transport address while preserving `openhome.haahr.me` as Host/SNI.
Credentials stay in an owner-only `/var/lib/openhome-tv/client.json`:

```json
{"apiKey":"PRIVATE","transportHost":"100.120.132.42","serverName":"openhome.haahr.me"}
```

The local server binds **127.0.0.1:39479** only. Every request must have
`Host: 127.0.0.1:39479` and `X-OpenHome-TV: 1`. Any `Origin` header, request body or chunked
encoding is rejected. There are no CORS headers or generic proxy routes.

- `GET /apps` reads Home Chooser launch points and their icons. OpenHome excludes its own
  launcher, stock Home, Alexa and hidden promotional apps.
- `POST /apps/{launchPointId}` launches an entry from the last successful list. The local
  service takes the app ID and parameters from that list. Clients cannot supply a payload.
- `GET /state`: same-day weather and recovery display values. Weather follows Axum's validity;
  recovery refreshes after 60 seconds. Concurrent reads share a refresh. Failures retain only
  same-day values, explicitly stale; weather older than six hours is unavailable. A Copenhagen
  day change discards yesterday's values, including reads that cross midnight.
- `POST /command/lights-on`, `/command/lights-off`, `/command/speaker-bluetooth`,
  `/command/speaker-optical`: four exact actions, no body. Commands have one global in-flight
  slot and at most one start per second. HTTP 200 `{ "state": "accepted" }` acknowledges only
  that Axum accepted the request. It does not report physical device state. Commands never retry.

`/state` returns only:

```text
day
weather: state, temperature, code, high, low, rain, wind, fetchedAt, validUntil
recovery: state, charge, rest, effort, freshness, updatedAt
```

Weather state is `fresh`, `stale` or `unavailable`. Recovery state uses the same values for
transport freshness; its separate `freshness` field preserves NOOP's `confirmed`, `partial`,
`unconfirmed` or `unknown`. Measurements can be null; zero is an observed value. Recovery
figures come from Axum's three derived scores, including its Rest formula. Private identifiers,
coordinates, journals, raw errors and API credentials never enter the response.

API reads have a seven-second absolute deadline; commands have twelve seconds. Responses are
limited to 512 KiB. Redirects, malformed JSON, and command responses lacking a string `message`
are rejected. TLS verification stays enabled.

Tests: `node tv/bridge/test.js` from the repository root, through the repository's development
shell/TV check recipe. All test data is synthetic. Tests use an ephemeral loopback server and
a fake HTTPS transport; they never call the real API or control devices.

## Lifecycles

`lifecycles.js` owns every state and transition; `client.js` does the IO and passes events in.
Both files are installed together. Weather and recovery are separate observations, each with its
own freshness deadlines; neither implies the other.

| Lifecycle | States | Exits |
| --- | --- | --- |
| Observation | `unavailable`, `fresh`, `stale` | Own deadlines, or a Copenhagen day change; results for another day are ignored |
| Refresh | `idle`, `refreshing` | Every bounded upstream request settles, even when processing one fails; only the current flight writes or settles. After a processing failure the next request waits for the 60-second retry deadline |
| Command admission | `idle`, `sending` | Success, rejection, invalid body or the 12-second request deadline; the one-second start deadline is never released early |

Restart clears all in-memory state. The launcher mirrors this: a state read is stale-marked on a
non-200, invalid body or 10-second abort; a command is accepted or uncertain (14-second abort),
never retried, and an accepted command is acknowledgement only.

## Demo data for filming

`just tv-demo-start` swaps the client for `demo.js`, which answers today's recovery from the Dashboard's
Demo data snapshot (the capture day's scores, shifted to today) and sends every other request, including
weather and commands, through the real client and its credentials. `just tv-demo-stop` restores the real
client. The demo flag lives in `/tmp` so rebooting restores the real client.
Neither recipe runs `pearwebos on`: open the launcher yourself.
