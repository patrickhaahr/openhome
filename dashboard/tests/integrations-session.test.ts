import { once } from "node:events"
import { createServer } from "node:http"
import { afterEach, expect, test, vi } from "vitest"
import { z } from "zod"
import { callback, manage } from "@/lib/integrations.server"

const origin = "https://dashboard.example"

const owner = "54677ccf-f4e7-4aeb-93fd-5d011d1bec4e"

const entry_id = "7fa5fa77-6198-462c-ac26-26555c86b8b2"

const session = "X".repeat(43)

const cookie = `__Host-openhome-member=${owner}.${session}`

const server = createServer()

const url = "http://proxy-internal/settings/integrations"

function post(
  data: Record<string, string>,
  credentials = cookie,
  source = origin
) {
  return manage(
    new Request(`${url}/manage`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Origin: source,
        Cookie: credentials,
        "X-Forwarded-Host": "forged.example",
      },
      body: JSON.stringify({ owner, ...data }),
    })
  )
}

afterEach(async () => {
  vi.unstubAllEnvs()

  if (server.listening) {
    server.closeAllConnections()
    server.close()
    await once(server, "close")
  }

  server.removeAllListeners("request")
})

async function upstream() {
  const calls: string[] = []

  server.on("request", (request, response) => {
    const path = request.url ?? ""

    expect(request.headers.authorization).toBe("Bearer synthetic-key")
    expect(request.headers["x-member-session"]).toBe(
      path.endsWith("/verify") ? undefined : session
    )
    let body = ""

    request.on("data", (chunk: Buffer) => {
      body += chunk.toString()
    })
    request.on("end", () => {
      calls.push(`${request.method} ${path} ${body}`)
      response.setHeader("Content-Type", "application/json")

      if (path.endsWith("/verify"))
        return response.end(JSON.stringify({ session }))

      if (path.endsWith("/start"))
        return response.end(
          JSON.stringify({ url: "https://trakt.tv.evil.test/oauth/authorize" })
        )

      if (path.endsWith("/integrations")) response.statusCode = 401

      return response.end(JSON.stringify({ token: "must-never-return" }))
    })
  })
  server.listen(0, "127.0.0.1")
  await once(server, "listening")
  const { port } = z.object({ port: z.number() }).parse(server.address())

  vi.stubEnv("OPENHOME_API_URL", `http://127.0.0.1:${port}`)
  vi.stubEnv("API_KEY", "synthetic-key")
  vi.stubEnv("DASHBOARD_ORIGIN", origin)

  return calls
}

test("member proof stays in a short-lived HttpOnly host cookie and a server-only header", async () => {
  const calls = await upstream()
  const verified = await post({ action: "verify", code: "fixture" }, "")

  expect(verified.headers.get("set-cookie")).toBe(
    `${cookie}; HttpOnly; SameSite=Lax; Max-Age=900; Path=/; Secure`
  )
  expect(verified.headers.get("cache-control")).toBe("no-store")
  expect(await verified.json()).toEqual({ ok: true, data: {} })

  const connect = await post({
    action: "connect",
    provider: "hardcover",
    token: "fixture-token",
  })

  expect(await connect.json()).toEqual({ ok: true, data: {} })
  expect(await (await post({ action: "status" })).json()).toEqual({
    ok: false,
    reason: "verification",
  })
  const locked = await post({ action: "lock" })

  expect(locked.headers.get("set-cookie")).toContain("Max-Age=0")
  expect(calls).toEqual([
    `POST /api/household-users/${owner}/integrations/verify {"code":"fixture"}`,
    `POST /api/household-users/${owner}/integrations/hardcover/connect {"token":"fixture-token"}`,
    `GET /api/household-users/${owner}/integrations `,
    `POST /api/household-users/${owner}/integrations/lock {}`,
  ])
})

test("cross-site posts, wrong owners and absent sessions never reach Axum", async () => {
  const calls = await upstream()

  for (const source of [
    "",
    "null",
    "https://forged.example",
    origin + ":8443",
  ]) {
    const response = await post(
      { action: "verify", code: "fixture" },
      "",
      source
    )

    expect(await response.json()).toEqual({ ok: false, reason: "invalid" })
  }

  for (const credentials of ["", cookie.replace(owner, entry_id)]) {
    const response = await post(
      { action: "disconnect", provider: "anilist" },
      credentials
    )

    expect(await response.json()).toEqual({ ok: false, reason: "verification" })
  }

  expect(calls).toEqual([])
})

test("OAuth forwards one code and state to the member-bound callback then redirects without secrets", async () => {
  const calls = await upstream()

  const request = (search: string) =>
    new Request(`${url}/callback/trakt?${search}`, { headers: { cookie } })

  for (const query of [
    "code=a",
    "state=b",
    "state=b&code=a&code=c",
    "state=b&code=a&error=denied",
  ]) {
    const denied = await callback(request(query), "trakt")
    expect(denied.headers.get("location")).toContain("oauth=failed")
  }

  expect(calls).toEqual([])

  const response = await callback(
    request("code=fixture-code&state=nonce"),
    "trakt"
  )

  expect(response.status).toBe(303)
  expect(response.headers.get("location")).toBe(
    `/settings/integrations?oauth=success&owner=${owner}`
  )
  expect(response.headers.get("referrer-policy")).toBe("no-referrer")
  expect(calls).toEqual([
    `POST /api/household-users/${owner}/integrations/trakt/callback {"code":"fixture-code","state":"nonce"}`,
  ])
  expect(
    await (await post({ action: "start", provider: "trakt" })).json()
  ).toEqual({ ok: false, reason: "unavailable" })
})

test("conflict choices are bound to the displayed conflict for both media types", async () => {
  const calls = await upstream()

  for (const provider of ["anilist", "trakt"]) {
    await post({
      action: "resolve",
      provider,
      entry_id,
      choice: "local",
      conflict_id: "revision",
    })
  }

  expect(calls).toEqual([
    `POST /api/household-users/${owner}/reading/connections/anilist/resolve {"entry_id":"${entry_id}","choice":"local","conflict_id":"revision"}`,
    `POST /api/household-users/${owner}/watchlist/entries/${entry_id}/resolve {"choice":"local","conflict_id":"revision"}`,
  ])
})

test("an absent public origin cannot silently trust a local proxy address", async () => {
  const calls = await upstream()
  vi.stubEnv("DASHBOARD_ORIGIN", undefined)

  const request = new Request(
    "http://localhost:3000/settings/integrations/manage",
    {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Origin: "http://localhost:3000",
      },
      body: JSON.stringify({ owner, action: "verify", code: "fixture" }),
    }
  )

  expect(await (await manage(request)).json()).toEqual({
    ok: false,
    reason: "invalid",
  })
  expect(calls).toEqual([])
})
