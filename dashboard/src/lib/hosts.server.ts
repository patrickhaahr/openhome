import "@tanstack/react-start/server-only"
import { hostSnapshot, type Host, type Command, type HostRead } from "./hosts"
import { decodeJson, requestOpenHome } from "./openhome.server"

export async function requestHost(
  host: Host,
  action?: Command["action"]
): Promise<HostRead> {
  const request = await requestOpenHome({
    path: `/api/hosts/${host}/${action ?? "status"}`,
    method: action ? "POST" : "GET",
    timeoutMs: 20000,
  })

  const unknown = { phase: "unavailable", reason: "unconfirmed" } as const

  if (request.state !== "received") return unknown
  const { response } = request

  switch (response.status) {
    case 409:
      return { phase: "unavailable", reason: "conflict" }
    case 429:
      return { phase: "unavailable", reason: "limited" }
    case 503:
      return { phase: "unavailable", reason: "unconfigured" }
  }

  if (response.status !== (action ? 202 : 200)) return unknown
  const snapshot = await decodeJson(response, hostSnapshot)

  if (
    snapshot?.host !== host ||
    (action && (snapshot.phase !== "pending" || snapshot.action !== action))
  )
    return unknown

  return snapshot
}
