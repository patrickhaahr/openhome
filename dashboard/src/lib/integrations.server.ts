import "@tanstack/react-start/server-only"
import { z } from "zod"
import { cookieValue } from "./nav-layout"
import { decodeJson, requestOpenHome } from "./openhome.server"
import { authorization, failure, integration, operation } from "./integrations"

const headers = {
  "Cache-Control": "no-store",
  "Referrer-Policy": "no-referrer",
}

const token = z.string().regex(/^[A-Za-z0-9_-]{43}$/)

function session(request: Request) {
  const origin = process.env.DASHBOARD_ORIGIN

  if (origin === undefined || !URL.canParse(origin)) return
  const url = new URL(origin)

  if (url.origin !== origin) return

  const loopback =
    url.protocol === "http:" &&
    ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)

  if (!loopback && url.protocol !== "https:") return

  const name = loopback ? "openhome-preview-member" : "__Host-openhome-member"

  const cookie = (value: string) =>
    `${name}=${value}; HttpOnly; SameSite=Lax; Max-Age=${value === "" ? 0 : 900}; ${loopback ? "Path=/settings/integrations" : "Path=/; Secure"}`

  const current = cookieValue(request.headers.get("cookie") ?? "", name)
  const member = z.tuple([z.uuid(), token]).safeParse(current?.split(".")).data

  return { origin, loopback, cookie, member }
}

function denied(reason: z.infer<typeof failure>["reason"]) {
  return Response.json({ ok: false, reason }, { headers })
}

type Command = z.infer<typeof operation>

function target(command: Exclude<Command, { action: "verify" }>) {
  const base = `/api/household-users/${command.owner}` as const

  switch (command.action) {
    case "status":
      return { path: `${base}/integrations`, method: "GET" } as const
    case "lock":
      return {
        path: `${base}/integrations/lock`,
        method: "POST",
        json: {},
      } as const
    case "resolve": {
      const { provider, entry_id, choice, conflict_id } = command

      if (provider === "trakt")
        return {
          path: `${base}/watchlist/entries/${entry_id}/resolve`,
          method: "POST",
          json: { choice, conflict_id },
        } as const

      return {
        path: `${base}/reading/connections/${provider}/resolve`,
        method: "POST",
        json: { entry_id, choice, conflict_id },
      } as const
    }

    case "connect":
    case "disconnect":
    case "enable":
    case "start":
    case "sync":
    case "test":
      return {
        path: `${base}/integrations/${command.provider}/${command.action}`,
        method: "POST",
        json: command.action === "connect" ? { token: command.token } : {},
      } as const
  }
}

function authorized(url: string, provider: string, loopback: boolean) {
  const target = new URL(url)

  if (target.username !== "" || target.password !== "") return false

  if (
    loopback &&
    target.protocol === "http:" &&
    target.hostname === "127.0.0.1"
  )
    return target.pathname === `/${provider}/oauth/authorize`

  return (
    (provider === "anilist" &&
      target.origin === "https://anilist.co" &&
      target.pathname === "/api/v2/oauth/authorize") ||
    (provider === "trakt" &&
      target.origin === "https://trakt.tv" &&
      target.pathname === "/oauth/authorize")
  )
}

export async function manage(request: Request) {
  const access = session(request)

  if (
    !access ||
    request.headers.get("Origin") !== access.origin ||
    request.headers.get("Content-Type") !== "application/json" ||
    Number(request.headers.get("Content-Length")) > 32768
  )
    return denied("invalid")

  const command = operation.safeParse(
    await request.json().catch(() => null)
  ).data

  if (!command) return denied("invalid")

  if (command.action === "verify") {
    const result = await requestOpenHome({
      path: `/api/household-users/${command.owner}/integrations/verify`,
      method: "POST",
      json: { code: command.code },
      timeoutMs: 5000,
    })

    if (result.state === "rejected-credential") return denied("verification")

    if (result.state !== "received") return denied("unavailable")

    if (result.response.status === 429) return denied("limited")

    if (!result.response.ok) return denied("verification")

    const verified = await decodeJson(
      result.response,
      z.object({ session: token })
    )

    if (!verified) return denied("unavailable")

    return Response.json(
      { ok: true, data: {} },
      {
        headers: {
          ...headers,
          "Set-Cookie": access.cookie(`${command.owner}.${verified.session}`),
        },
      }
    )
  }

  if (!access.member || access.member[0] !== command.owner)
    return denied("verification")

  const result = await requestOpenHome({
    ...target(command),
    memberSession: access.member[1],
    timeoutMs: 45000,
  })

  if (command.action === "lock")
    return Response.json(
      { ok: true, data: {} },
      { headers: { ...headers, "Set-Cookie": access.cookie("") } }
    )

  if (result.state === "rejected-credential") return denied("verification")

  if (result.state !== "received") return denied("unavailable")
  const { response } = result

  if (response.status === 409) return denied("conflict")

  if (response.status === 429) return denied("limited")

  if (!response.ok)
    return denied(response.status >= 500 ? "unavailable" : "invalid")

  if (command.action === "status") {
    const data = await decodeJson(response, integration.array())

    return data
      ? Response.json({ ok: true, data }, { headers })
      : denied("unavailable")
  }

  if (command.action === "start") {
    const data = await decodeJson(response, authorization)

    if (
      data?.url === undefined ||
      !authorized(data.url, command.provider, access.loopback)
    )
      return denied("unavailable")

    return Response.json({ ok: true, data }, { headers })
  }

  return Response.json({ ok: true, data: {} }, { headers })
}

export async function callback(request: Request, provider: string) {
  const member = session(request)?.member
  const query = new URL(request.url).searchParams
  const redirect = new URLSearchParams({ oauth: "failed" })

  if (member && (provider === "anilist" || provider === "trakt")) {
    const [owner, memberSession] = member

    redirect.set("owner", owner)
    const code = query.get("code")
    const state = query.get("state")

    if (
      state !== null &&
      state !== "" &&
      code !== null &&
      code !== "" &&
      !query.has("error") &&
      query.getAll("state").length === 1 &&
      query.getAll("code").length === 1
    ) {
      const result = await requestOpenHome({
        path: `/api/household-users/${owner}/integrations/${provider}/callback`,
        method: "POST",
        json: { code, state },
        memberSession,
        timeoutMs: 45000,
      })

      if (result.state === "received" && result.response.ok)
        redirect.set("oauth", "success")
    }
  }

  return new Response(null, {
    status: 303,
    headers: { ...headers, Location: `/settings/integrations?${redirect}` },
  })
}
