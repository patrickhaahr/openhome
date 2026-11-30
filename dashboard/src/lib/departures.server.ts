import "@tanstack/react-start/server-only"
import type { DataMode } from "./demo/data-mode"
import { requestOpenHome } from "./openhome.server"
import {
  demoStop,
  departuresRead,
  unavailableDepartures,
  type DeparturesRead,
} from "./departures"

export function departuresQuery(
  mode: DataMode
): Record<string, string> | undefined {
  return mode === "demo" ? { stop: String(demoStop) } : undefined
}

export async function readDepartures(mode: DataMode): Promise<DeparturesRead> {
  const result = await requestOpenHome({
    path: "/api/departures",
    method: "GET",
    timeoutMs: 7000,
    query: departuresQuery(mode),
  })

  if (result.state !== "received" || !result.response.ok)
    return unavailableDepartures

  try {
    const parsed = departuresRead.safeParse(await result.response.json())

    return parsed.success ? parsed.data : unavailableDepartures
  } catch {
    return unavailableDepartures
  }
}
