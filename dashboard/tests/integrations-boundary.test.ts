import { createServer, type IncomingMessage, type Server } from "node:http"
import { once } from "node:events"
import { afterEach, expect, test, vi } from "vitest"
import { z } from "zod"
import { changeAdguard, readAdguard } from "@/lib/adguard.server"
import { readPuzzle, readSolution, sendGuess } from "@/lib/chess.server"
import { readOnThisDay, readWall } from "@/lib/photos.server"
import { requestHost } from "@/lib/hosts.server"

const apiKey = "synthetic-dashboard-api-key"

const servers: Server[] = []

afterEach(async () => {
  vi.unstubAllEnvs()

  for (const server of servers.splice(0)) {
    server.closeAllConnections()
    server.close()
    await once(server, "close")
  }
})

type Seen = { method: string; url: string; body: string }

async function upstream(
  answer: (request: Seen) => { status: number; body: unknown }
): Promise<Seen[]> {
  const seen: Seen[] = []

  const server = createServer((request: IncomingMessage, response) => {
    expect(request.headers.authorization).toBe(`Bearer ${apiKey}`)
    let body = ""

    request.on("data", (chunk: Buffer) => {
      body += chunk.toString()
    })
    request.on("end", () => {
      const entry = {
        method: request.method ?? "",
        url: request.url ?? "",
        body,
      }

      seen.push(entry)
      const { status, body: payload } = answer(entry)
      response.writeHead(status, { "Content-Type": "application/json" })
      response.end(JSON.stringify(payload))
    })
  })

  servers.push(server)
  server.listen(0, "127.0.0.1")
  await once(server, "listening")
  const { port } = z.object({ port: z.number() }).parse(server.address())
  vi.stubEnv("OPENHOME_API_URL", `http://127.0.0.1:${port}`)
  vi.stubEnv("API_KEY", apiKey)

  return seen
}

const status = (enabled: boolean, duration = 0) => ({
  protection_enabled: enabled,
  protection_disabled_duration: duration,
  protection_disabled_until: null,
  version: "v0.107.0",
  running: true,
})

test("AdGuard reads and changes go through the Axum routes and report AdGuard's answer", async () => {
  let enabled = true
  let paused = 0

  const seen = await upstream(({ method, url, body }) => {
    if (method === "POST" && url === "/api/adguard/pause") {
      const minutes = z.object({ minutes: z.number() }).parse(JSON.parse(body))
      enabled = false
      paused = minutes.minutes * 60_000
    } else if (method === "POST" && url === "/api/adguard/enable") {
      enabled = true
      paused = 0
    } else if (method === "POST" && url === "/api/adguard/disable") {
      return { status: 500, body: { error: "An internal error occurred" } }
    }

    return { status: 200, body: status(enabled, paused) }
  })

  const first = await readAdguard()
  expect(first.state === "available" && first.snapshot.protection).toEqual({
    state: "on",
  })

  const pause = await changeAdguard({ action: "pause", minutes: 10 })
  expect(pause.state === "available" && pause.snapshot.protection.state).toBe(
    "paused"
  )

  if (
    pause.state === "available" &&
    pause.snapshot.protection.state === "paused"
  )
    expect(
      new Date(pause.snapshot.protection.until).getTime() -
        new Date(pause.snapshot.checkedAt).getTime()
    ).toBe(600_000)

  expect(await changeAdguard({ action: "disable" })).toMatchObject({
    state: "unavailable",
    reason: "upstream-failed",
  })

  const resumed = await changeAdguard({ action: "enable" })
  expect(
    resumed.state === "available" && resumed.snapshot.protection.state
  ).toBe("on")
  expect(seen.map(({ method, url }) => `${method} ${url}`)).toEqual([
    "GET /api/adguard/status",
    "POST /api/adguard/pause",
    "POST /api/adguard/disable",
    "POST /api/adguard/enable",
  ])
})

test("Axum's unconfigured AdGuard answer reads as missing setup, not as off", async () => {
  await upstream(() => ({
    status: 503,
    body: { error: "AdGuard is not configured", status: 503 },
  }))

  expect(await readAdguard()).toMatchObject({
    state: "unavailable",
    reason: "not-configured",
  })
  expect(await changeAdguard({ action: "enable" })).toMatchObject({
    state: "unavailable",
    reason: "not-configured",
  })
})

test("puzzle reads, guesses and solutions follow the /api/puzzles contract", async () => {
  const fen = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1"
  let lichess = 200

  const seen = await upstream(({ method, url }) => {
    if (url === "/api/puzzles/daily")
      return lichess === 200
        ? {
            status: 200,
            body: { id: "zZ0x1", fen, rating: 1520, themes: ["mateIn1"] },
          }
        : { status: lichess, body: { error: "Lichess puzzles unavailable" } }

    if (method === "POST" && url === "/api/puzzles/zZ0x1/guess")
      return {
        status: 200,
        body: { correct: true, solved: true, reply: null, fen },
      }

    if (url === "/api/puzzles/zZ0x1/solution")
      return { status: 200, body: { moves: ["d1d8"] } }

    return { status: 404, body: { error: "Puzzle expired" } }
  })

  expect(await readPuzzle("daily")).toEqual({
    state: "ready",
    kind: "daily",
    puzzle: { id: "zZ0x1", fen, rating: 1520, themes: ["mateIn1"] },
  })
  expect(await sendGuess("zZ0x1", ["d1d8"])).toEqual({
    state: "answered",
    reply: { correct: true, solved: true, reply: null, fen },
  })
  expect(JSON.parse(seen[1]?.body ?? "{}")).toEqual({ moves: ["d1d8"] })
  expect(await readSolution("zZ0x1")).toEqual({
    state: "ready",
    moves: ["d1d8"],
  })
  expect(await sendGuess("gone1", ["d1d8"])).toEqual({
    state: "failed",
    reason: "not-found",
  })

  lichess = 503
  expect(await readPuzzle("daily")).toEqual({
    state: "unavailable",
    kind: "daily",
    reason: "upstream-failed",
  })
})

test("only the slideshow asks Axum for capture metadata", async () => {
  const album = "00000000-0000-4000-8000-000000000001"
  const asset = "00000000-0000-4000-8000-000000000002"

  const seen = await upstream(({ url }) =>
    url.startsWith("/api/photos/on-this-day")
      ? {
          status: 200,
          body: {
            state: "ready",
            photos: {
              date: "06-01",
              photo_count: 0,
              items: [],
              page: 0,
              next_page: null,
            },
          },
        }
      : {
          status: 200,
          body: {
            state: "ready",
            photos: {
              album: {
                id: album,
                name: "Demo places",
                photo_count: 1,
                cover_id: null,
                first_month: null,
                last_month: null,
                missing: false,
              },
              assets: [asset],
              metadata: {
                [asset]: {
                  taken_at: "2025-06-01T09:15:00",
                  location: "Roskilde",
                },
              },
              page: 0,
              next_page: null,
            },
          },
        }
  )

  await readWall(album, 0)
  const wall = await readWall(album, 0, true)
  await readOnThisDay(undefined, 0, true)

  expect(seen.map(({ url }) => url)).toEqual([
    `/api/photos/albums/${album}?page=0`,
    `/api/photos/albums/${album}?page=0&slideshow=true`,
    "/api/photos/on-this-day?page=0&slideshow=true",
  ])
  expect(wall.state === "ready" && wall.wall.items[0]).toEqual({
    album,
    asset,
    takenAt: "2025-06-01T09:15:00",
    location: "Roskilde",
  })
})

test("rejected AdGuard credentials are distinct from an absent integration", async () => {
  await upstream(() => ({
    status: 503,
    body: { error: "AdGuard rejected the configured credentials", status: 503 },
  }))

  expect(await readAdguard()).toMatchObject({
    state: "unavailable",
    reason: "adguard-credential",
  })
})

test("rated starts, guesses and reveals use POST and retain the server's outcome", async () => {
  const id = "00000000-0000-4000-8000-000000000001"
  const fen = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1"

  const seen = await upstream(({ url }) => {
    if (url.endsWith("/rated"))
      return {
        status: 200,
        body: { id, fen, rating: 1500, themes: [], rated_available: true },
      }

    if (url.endsWith("/guess"))
      return {
        status: 200,
        body: {
          correct: false,
          solved: false,
          illegal: true,
          reply: null,
          fen,
        },
      }

    return { status: 200, body: { moves: ["d1d8"], rating: "lost" } }
  })

  expect(await readPuzzle("rated")).toMatchObject({
    kind: "rated",
    puzzle: { id, rated_available: true },
  })
  expect(await sendGuess(id, ["d1e2"])).toMatchObject({
    reply: { illegal: true },
  })
  expect(await readSolution(id, true)).toEqual({
    state: "ready",
    moves: ["d1d8"],
    rating: "lost",
  })
  expect(seen.map(({ method, url }) => [method, url])).toEqual([
    ["POST", "/api/puzzles/rated"],
    ["POST", `/api/puzzles/${id}/guess`],
    ["POST", `/api/puzzles/${id}/solution`],
  ])
})

test("host controls authenticate empty POSTs, check dispatch and reject mismatched replies", async () => {
  const online = {
    host: "nika",
    status: "online",
    phase: "idle",
    action: null,
    operation_id: null,
  }

  const reboot = {
    ...online,
    phase: "pending",
    action: "reboot",
    operation_id: "50a27603-189a-4a2d-b6d2-59e81da08f77",
  }

  const seen = await upstream(({ url }) => {
    if (url.endsWith("/reboot") || url.endsWith("/wake"))
      return { status: 202, body: reboot }

    if (url.endsWith("/shutdown")) return { status: 200, body: online }

    return { status: 200, body: online }
  })

  expect(await requestHost("nika")).toEqual(online)
  expect(await requestHost("nika", "reboot")).toEqual(reboot)
  expect(await requestHost("nika", "wake")).toMatchObject({
    phase: "unavailable",
  })
  expect(await requestHost("nika", "shutdown")).toMatchObject({
    phase: "unavailable",
  })
  expect(await requestHost("zaza")).toMatchObject({ phase: "unavailable" })
  expect(seen).toEqual([
    { method: "GET", url: "/api/hosts/nika/status", body: "" },
    { method: "POST", url: "/api/hosts/nika/reboot", body: "" },
    { method: "POST", url: "/api/hosts/nika/wake", body: "" },
    { method: "POST", url: "/api/hosts/nika/shutdown", body: "" },
    { method: "GET", url: "/api/hosts/zaza/status", body: "" },
  ])
})

test.each([
  [409, "conflict"],
  [429, "limited"],
  [502, "unconfirmed"],
  [503, "unconfigured"],
])("host errors omit backend details at %i", async (status, reason) => {
  await upstream(() => ({
    status: Number(status),
    body: { error: "private address" },
  }))
  expect(await requestHost("nika", "reboot")).toEqual({
    phase: "unavailable",
    reason,
  })
})
