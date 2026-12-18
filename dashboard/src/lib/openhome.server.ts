import "@tanstack/react-start/server-only"
import { z } from "zod"
import type {
  ConnectionFailure,
  ResourceFailure,
  SaveResult,
} from "./connection"
import { answerDemo } from "./demo/demo.server"

type PrivateConnection = {
  baseUrl: URL
  headers: Headers
}

function parseConfiguration():
  | { state: "ready"; connection: PrivateConnection }
  | { state: "missing-configuration" | "invalid-configuration" } {
  const baseUrl = process.env.OPENHOME_API_URL?.trim()
  const apiKey = process.env.API_KEY?.trim()

  if (
    baseUrl === undefined ||
    baseUrl === "" ||
    apiKey === undefined ||
    apiKey === ""
  ) {
    return { state: "missing-configuration" }
  }

  try {
    const url = new URL(baseUrl)

    if (
      (url.protocol !== "http:" && url.protocol !== "https:") ||
      url.username !== "" ||
      url.password !== "" ||
      url.search !== "" ||
      url.hash !== "" ||
      /\s/.test(apiKey)
    ) {
      return { state: "invalid-configuration" }
    }

    return {
      state: "ready",
      connection: {
        baseUrl: url,
        headers: new Headers({ Authorization: `Bearer ${apiKey}` }),
      },
    }
  } catch {
    return { state: "invalid-configuration" }
  }
}

type JsonValue =
  | string
  | number
  | boolean
  | null
  | undefined
  | ReadonlyArray<JsonValue>
  | { readonly [key: string]: JsonValue }

type OpenHomeResponse =
  | { state: "received"; response: Response }
  | { state: Exclude<ConnectionFailure, "unavailable"> }

export async function requestOpenHome({
  path,
  method,
  timeoutMs,
  json,
  memberSession,
  query,
}: {
  path: `/api/${string}`
  method: "GET" | "POST" | "PUT" | "PATCH" | "DELETE"
  timeoutMs: number
  memberSession?: string
  query?: Record<string, string> | undefined
  json?: { readonly [key: string]: JsonValue }
}): Promise<OpenHomeResponse> {
  const demo = await answerDemo({ path, method, query: query ?? {} })

  if (demo !== undefined) return { state: "received", response: demo }

  const config = parseConfiguration()

  if (config.state !== "ready") return config

  const { baseUrl, headers } = config.connection
  baseUrl.pathname = `${baseUrl.pathname.replace(/\/$/, "")}${path}`

  if (query) baseUrl.search = new URLSearchParams(query).toString()

  if (memberSession !== undefined)
    headers.set("X-Member-Session", memberSession)

  if (json !== undefined) headers.set("Content-Type", "application/json")

  try {
    const response = await fetch(baseUrl, {
      method,
      headers,
      body: json === undefined ? null : JSON.stringify(json),
      cache: "no-store",
      redirect: "error",
      signal: AbortSignal.timeout(timeoutMs),
    })

    if (response.status === 401 || response.status === 403) {
      return { state: "rejected-credential" }
    }

    return { state: "received", response }
  } catch {
    return { state: "unreachable" }
  }
}

export async function decodeJson<T>(
  response: Response,
  schema: z.ZodType<T>
): Promise<T | undefined> {
  try {
    return schema.safeParse(await response.json()).data
  } catch {
    return undefined
  }
}

export async function readResponse<T, Failure extends string>(
  response: Response,
  schema: z.ZodType<T>,
  onStatus: (status: number) => Failure
): Promise<
  | { state: "available"; data: T }
  | { state: "unavailable"; reason: Failure | "unavailable" }
> {
  if (!response.ok)
    return { state: "unavailable", reason: onStatus(response.status) }

  const data = await decodeJson(response, schema)

  return data === undefined
    ? { state: "unavailable", reason: "unavailable" }
    : { state: "available", data }
}

export function createReader<Failure extends string>(
  onStatus: (status: number) => Failure
) {
  return async function read<T>(
    path: `/api/${string}`,
    schema: z.ZodType<T>,
    query?: Record<string, string>,
    timeoutMs = 5000
  ) {
    const result = await requestOpenHome({
      path,
      method: "GET",
      timeoutMs,
      query,
    })

    return result.state === "received"
      ? readResponse(result.response, schema, onStatus)
      : ({ state: "unavailable", reason: result.state } as const)
  }
}

export function resourceFailure(status: number): ResourceFailure {
  if (status === 400 || status === 422) return "invalid"

  if (status === 404) return "not-found"

  if (status === 409) return "conflict"

  return "unavailable"
}

export const readResource = createReader(resourceFailure)

export type Change =
  | { path: `/api/${string}`; method: "DELETE" }
  | {
      path: `/api/${string}`
      method: "POST" | "PATCH"
      json: { readonly [key: string]: JsonValue }
      schema: z.ZodType
    }

export async function saveChange<Failure extends string>(
  change: Change,
  onStatus: (status: number) => Failure,
  timeoutMs = 5000
): Promise<SaveResult<ConnectionFailure | Failure>> {
  const result = await requestOpenHome({ ...change, timeoutMs })

  if (result.state !== "received")
    return { state: "failed", reason: result.state }

  const { response } = result

  if (!response.ok)
    return { state: "failed", reason: onStatus(response.status) }

  const saved =
    change.method === "DELETE"
      ? response.status === 204
      : (await decodeJson(response, change.schema)) !== undefined

  return saved ? { state: "saved" } : { state: "failed", reason: "unavailable" }
}

const acknowledgement = z.object({ message: z.string() })

const errorBody = z.object({ error: z.string() })

export async function isAcknowledged(response: Response): Promise<boolean> {
  return (
    response.ok && (await decodeJson(response, acknowledgement)) !== undefined
  )
}

export async function readErrorMessage(
  response: Response
): Promise<string | undefined> {
  return (await decodeJson(response, errorBody))?.error
}

const imageHeaders = {
  "Cache-Control": "no-store",
  "X-Content-Type-Options": "nosniff",
  "Content-Security-Policy":
    "default-src 'none'; style-src 'unsafe-inline'; sandbox",
}

export function imageFailure(status: 404 | 503): Response {
  return new Response(null, { status, headers: imageHeaders })
}

export async function readImage({
  path,
  types,
  limit,
  cacheControl,
}: {
  path: `/api/${string}`
  types: string[]
  limit: number
  cacheControl: string
}): Promise<Response> {
  const result = await requestOpenHome({
    path,
    method: "GET",
    timeoutMs: 12000,
  })

  if (result.state !== "received") return imageFailure(503)
  const { response } = result
  const contentType = response.headers.get("content-type") ?? ""

  if (!response.ok || !types.includes(contentType)) {
    await response.body?.cancel()

    return imageFailure(response.status === 404 ? 404 : 503)
  }

  const body = await readBoundedBody(response, limit)

  if (body === undefined) return imageFailure(503)

  return new Response(body, {
    headers: {
      ...imageHeaders,
      "Cache-Control": cacheControl,
      "Content-Type": contentType,
    },
  })
}

async function readBoundedBody(
  response: Response,
  limit: number
): Promise<Uint8Array<ArrayBuffer> | undefined> {
  const reader = response.body?.getReader()

  if (reader === undefined) return undefined
  const chunks: Uint8Array[] = []
  let length = 0

  try {
    for (;;) {
      const chunk = await reader.read()

      if (chunk.done) break
      length += chunk.value.byteLength

      if (length > limit) {
        await reader.cancel()

        return undefined
      }

      chunks.push(chunk.value)
    }
  } catch {
    return undefined
  }

  return Buffer.concat(chunks, length)
}
