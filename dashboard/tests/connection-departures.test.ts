import { createServer } from "node:http"
import { expect, test } from "vitest"
import { apiKey, dashboard, listen } from "./support/connection-server"

const minuteMs = 60_000

function inMinutes(minutes: number): string {
  return new Date(
    Math.floor(Date.now() / minuteMs) * minuteMs + minutes * minuteMs
  ).toISOString()
}

async function render(url: string, path: string, cookie?: string) {
  const response = await fetch(`${url}${path}`, {
    headers: cookie === undefined ? {} : { Cookie: cookie },
  })

  expect(response.status).toBe(200)

  return response.text()
}

test("Demo data reads public stop 1000 on Home and Travel; live data sends no stop", async () => {
  const departures: string[] = []

  const upstream = createServer((request, response) => {
    expect(request.headers.authorization).toBe(`Bearer ${apiKey}`)
    const path = request.url ?? ""

    if (path.startsWith("/api/departures")) departures.push(path)
    response.writeHead(200, { "Content-Type": "application/json" })
    response.end(
      JSON.stringify(
        path.startsWith("/api/departures")
          ? {
              state: "available",
              board: {
                stop: { id: 1000, name: "Amagerhallen" },
                fetched_at: inMinutes(-2),
                departures: [
                  {
                    line: "34",
                    destination: "Vestamager",
                    planned_at: inMinutes(6),
                    expected_at: inMinutes(8),
                  },
                  {
                    line: "32",
                    destination: "Ørestad St.",
                    planned_at: inMinutes(12),
                    expected_at: inMinutes(12),
                  },
                ],
              },
            }
          : path === "/api/health"
            ? { status: "ok" }
            : { remotes: { lgtv: ["power"], edifier: ["bluetooth"] } }
      )
    )
  })

  const url = await dashboard({ url: await listen(upstream), key: apiKey })

  const demoHome = await render(url, "/", "openhome-data=demo")
  expect(demoHome).toContain("Vestamager")
  expect(demoHome).toContain('href="/travel#departures"')
  const demoTravel = await render(url, "/travel", "openhome-data=demo")
  expect(demoTravel).toContain("Amagerhallen")
  expect(demoTravel).toContain("Ørestad St.")
  expect(demoTravel).toContain("+2 min")
  expect(departures).toEqual([
    "/api/departures?stop=1000",
    "/api/departures?stop=1000",
  ])

  departures.length = 0
  await render(url, "/travel")
  expect(departures).toEqual(["/api/departures"])
})
