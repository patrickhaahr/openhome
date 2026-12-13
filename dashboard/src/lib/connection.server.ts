import "@tanstack/react-start/server-only"
import { z } from "zod"
import type { ConnectionHealth, ConnectionState } from "./connection"
import { decodeJson, requestOpenHome } from "./openhome.server"

const healthResponse = z.object({ status: z.literal("ok") })

async function checkHealth(): Promise<ConnectionState> {
  const result = await requestOpenHome({
    path: "/api/health",
    method: "GET",
    timeoutMs: 4000,
  })

  if (result.state !== "received") return result.state

  if (!result.response.ok) return "unavailable"

  return (await decodeJson(result.response, healthResponse)) === undefined
    ? "unavailable"
    : "connected"
}

export async function readConnectionHealth(): Promise<ConnectionHealth> {
  const state = await checkHealth()

  return { state, checkedAt: new Date().toISOString() }
}
