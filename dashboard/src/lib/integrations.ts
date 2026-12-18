import { z } from "zod"

export const provider = z.enum(["anilist", "hardcover", "metron", "trakt"])

export type Provider = z.infer<typeof provider>

export const integration = z.object({
  provider,
  state: z.enum([
    "connected",
    "disconnected",
    "unconfigured",
    "retrying",
    "reauthorize",
    "permission_required",
    "syncing",
    "conflict",
  ]),
  last_success: z.string().nullable(),
  error: z.string().nullable(),
  expires_at: z.int().nullable(),
  configured: z.boolean(),
  server_credentials: z.boolean(),
  oauth: z.boolean(),
  linked: z.boolean(),
})

export type Integration = z.infer<typeof integration>

const manage = z.enum([
  "start",
  "connect",
  "enable",
  "test",
  "sync",
  "disconnect",
])

const resolution = z.enum(["local", "remote"])

export const operation = z.discriminatedUnion("action", [
  z.object({
    owner: z.uuid(),
    action: z.literal("verify"),
    code: z.string().min(1).max(1024),
  }),
  z.object({ owner: z.uuid(), action: z.enum(["status", "lock"]) }),
  z.object({
    owner: z.uuid(),
    action: manage,
    provider,
    token: z.string().min(1).max(16384).optional(),
  }),
  z.object({
    owner: z.uuid(),
    action: z.literal("resolve"),
    provider,
    entry_id: z.uuid(),
    choice: resolution,
    conflict_id: z.string().min(1).max(1024),
  }),
])

export const authorization = z.object({ url: z.url().optional() })

export const failure = z.object({
  ok: z.literal(false),
  reason: z.enum([
    "verification",
    "unavailable",
    "conflict",
    "invalid",
    "limited",
  ]),
})

export type Result<T> = { ok: true; data: T } | z.infer<typeof failure>

async function send<T>(
  command: z.infer<typeof operation>,
  schema: z.ZodType<T>
): Promise<Result<T>> {
  try {
    const response = await fetch("/settings/integrations/manage", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      credentials: "same-origin",
      redirect: "error",
      cache: "no-store",
      body: JSON.stringify(command),
    })

    const reply = z.union([
      failure,
      z.object({ ok: z.literal(true), data: schema }),
    ])

    return reply.parse(await response.json())
  } catch {
    return { ok: false, reason: "unavailable" }
  }
}

export function requestIntegrations(owner: string) {
  return send({ owner, action: "status" }, integration.array())
}

export function verifyMember(owner: string, code: string) {
  return send({ owner, action: "verify", code }, z.object({}))
}

export function lockMember(owner: string) {
  return send({ owner, action: "lock" }, z.object({}))
}

export function manageIntegration(
  owner: string,
  provider: Provider,
  action: z.infer<typeof manage>,
  body?: { token: string }
) {
  return send({ owner, provider, action, ...body }, authorization)
}

export function resolveIntegration(
  owner: string,
  provider: Provider,
  entry_id: string,
  choice: z.infer<typeof resolution>,
  conflict_id: string
) {
  return send(
    { owner, action: "resolve", provider, entry_id, choice, conflict_id },
    z.object({})
  )
}
