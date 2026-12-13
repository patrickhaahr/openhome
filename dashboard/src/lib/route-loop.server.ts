import "@tanstack/react-start/server-only"
import { decodeJson, requestOpenHome } from "./openhome.server"
import {
  activeRouteRead,
  unavailableActiveRoute,
  type ActiveRouteRead,
  type RouteSelectionRead,
  loopRead,
  loopRejection,
  unavailableLoop,
  type LoopRead,
  type LoopRequest,
} from "./route-loop"

export async function generateLoops(request: LoopRequest): Promise<LoopRead> {
  const result = await requestOpenHome({
    path: "/api/routes/loops",
    method: "POST",
    timeoutMs: 40_000,
    json: request,
  })

  if (result.state !== "received") return unavailableLoop

  const { response } = result

  if (response.status === 400) {
    const rejection = await decodeJson(response, loopRejection)

    return rejection === undefined
      ? unavailableLoop
      : { state: "rejected", message: rejection.error }
  }

  if (!response.ok) return unavailableLoop

  return (await decodeJson(response, loopRead)) ?? unavailableLoop
}

export async function readActiveRoute(): Promise<ActiveRouteRead> {
  const result = await requestOpenHome({
    path: "/api/routes/active",
    method: "GET",
    timeoutMs: 8000,
  })

  if (result.state !== "received" || !result.response.ok)
    return unavailableActiveRoute

  return (
    (await decodeJson(result.response, activeRouteRead)) ??
    unavailableActiveRoute
  )
}

export async function selectActiveRoute(selection: {
  route_id: string
}): Promise<RouteSelectionRead> {
  const result = await requestOpenHome({
    path: "/api/routes/active",
    method: "PUT",
    timeoutMs: 8000,
    json: selection,
  })

  if (result.state === "received") {
    if (result.response.status === 409)
      return { state: "failed", reason: "candidate-unavailable" }

    if (result.response.ok) {
      const route = await decodeJson(result.response, activeRouteRead)

      if (route?.state === "selected") return route
    }
  }

  return { state: "failed", reason: "connection-unavailable" }
}
