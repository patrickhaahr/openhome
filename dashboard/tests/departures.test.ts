import { createServer } from "node:http"
import { once } from "node:events"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { z } from "zod"
import { keepUpcoming } from "@/components/live-departures"
import {
  delayMinutes,
  departuresRead,
  minutesUntil,
  upcomingDepartures,
  type DeparturesRead,
} from "@/lib/departures"
import { readDepartures } from "@/lib/departures.server"

const board = departuresRead.parse({
  state: "available",
  board: {
    stop: { id: 1000, name: "Amagerhallen" },
    fetched_at: "2026-11-30T21:50:00Z",
    departures: [
      {
        line: "32",
        destination: "Ørestad St.",
        planned_at: "2026-11-30T22:04:00Z",
        expected_at: "2026-11-30T22:04:00Z",
      },
      {
        line: "34",
        destination: "Vestamager",
        planned_at: "2026-11-30T21:55:00Z",
        expected_at: "2026-11-30T21:56:32Z",
      },
      {
        line: "34",
        destination: "Vestamager",
        planned_at: "2026-11-30T21:52:00Z",
        expected_at: "2026-11-30T21:51:10Z",
      },
    ],
  },
})

const available = (read: DeparturesRead) => {
  if (read.state !== "available") throw new Error("expected a board")

  return read.board
}

test("only departures still to leave count, soonest expected first", () => {
  const rows = upcomingDepartures(
    available(board),
    new Date("2026-11-30T21:52:00Z")
  )

  expect(rows.map((row) => row.expected_at)).toEqual([
    "2026-11-30T21:56:32Z",
    "2026-11-30T22:04:00Z",
  ])
})

test("minutes until count clock minutes, so they agree with the times shown", () => {
  const [next] = upcomingDepartures(
    available(board),
    new Date("2026-11-30T21:51:50Z")
  )

  if (next === undefined) throw new Error("expected a departure")
  expect(minutesUntil(next, new Date("2026-11-30T21:51:50Z"))).toBe(5)
  expect(minutesUntil(next, new Date("2026-11-30T21:56:05Z"))).toBe(0)
})

test("delay is expected against planned, rounded to whole minutes", () => {
  const [late, early] = available(board).departures.slice(1)

  if (late === undefined || early === undefined)
    throw new Error("expected departures")
  expect(delayMinutes(late)).toBe(2)
  expect(delayMinutes(early)).toBe(-1)
})

test("a failed re-read keeps a board that still has buses to come", () => {
  const failed: DeparturesRead = {
    state: "unavailable",
    reason: "provider-unavailable",
  }

  expect(keepUpcoming(board, failed, new Date("2026-11-30T21:58:00Z"))).toBe(
    board
  )
  expect(keepUpcoming(board, failed, new Date("2026-11-30T22:05:00Z"))).toBe(
    failed
  )
  expect(
    keepUpcoming(
      board,
      { state: "unavailable", reason: "missing-configuration" },
      new Date("2026-11-30T21:58:00Z")
    ).state
  ).toBe("unavailable")
})

let requests: string[] = []

const upstream = createServer((request, response) => {
  requests.push(request.url ?? "")
  response.writeHead(200, { "Content-Type": "application/json" })
  response.end(JSON.stringify(board))
})

beforeEach(async () => {
  requests = []
  upstream.listen(0, "127.0.0.1")
  await once(upstream, "listening")
  const { port } = z.object({ port: z.number() }).parse(upstream.address())
  vi.stubEnv("OPENHOME_API_URL", `http://127.0.0.1:${port}`)
  vi.stubEnv("API_KEY", "synthetic-dashboard-api-key")
})

afterEach(async () => {
  vi.unstubAllEnvs()
  upstream.closeAllConnections()
  upstream.close()
  await once(upstream, "close")
})

test("Demo data always asks for public stop 1000; live data leaves the stop to OpenHome", async () => {
  expect(await readDepartures("demo")).toEqual(board)
  expect(await readDepartures("live")).toEqual(board)
  expect(requests).toEqual(["/api/departures?stop=1000", "/api/departures"])
})
