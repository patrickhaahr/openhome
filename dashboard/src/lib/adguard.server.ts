import "@tanstack/react-start/server-only"
import {
  adguardFailure,
  adguardStatus,
  protectionOf,
  type AdguardAction,
  type AdguardRead,
} from "./adguard"
import {
  decodeJson,
  readErrorMessage,
  requestOpenHome,
} from "./openhome.server"

async function settle(
  request: Parameters<typeof requestOpenHome>[0]
): Promise<AdguardRead> {
  const result = await requestOpenHome(request)
  const checkedAt = new Date()

  if (result.state !== "received")
    return {
      state: "unavailable",
      reason: result.state,
      checkedAt: checkedAt.toISOString(),
    }

  const { response } = result

  if (!response.ok) {
    const message = await readErrorMessage(response)

    return {
      state: "unavailable",
      reason: adguardFailure(response.status, message),
      checkedAt: checkedAt.toISOString(),
    }
  }

  const status = await decodeJson(response, adguardStatus)

  if (status === undefined)
    return {
      state: "unavailable",
      reason: "unavailable",
      checkedAt: checkedAt.toISOString(),
    }

  return {
    state: "available",
    snapshot: {
      protection: protectionOf(status, checkedAt),
      version: status.version,
      checkedAt: checkedAt.toISOString(),
    },
  }
}

export function readAdguard(): Promise<AdguardRead> {
  return settle({ path: "/api/adguard/status", method: "GET", timeoutMs: 8000 })
}

export function changeAdguard(action: AdguardAction): Promise<AdguardRead> {
  if (action.action === "pause")
    return settle({
      path: "/api/adguard/pause",
      method: "POST",
      json: { minutes: action.minutes },
      timeoutMs: 35000,
    })

  return settle({
    path: `/api/adguard/${action.action}`,
    method: "POST",
    timeoutMs: 35000,
  })
}
