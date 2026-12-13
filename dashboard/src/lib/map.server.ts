import "@tanstack/react-start/server-only"
import { decodeJson, requestOpenHome } from "./openhome.server"
import { mapOriginRead, unavailableMapOrigin, type MapOriginRead } from "./map"

export async function readMapOrigin(): Promise<MapOriginRead> {
  const result = await requestOpenHome({
    path: "/api/map",
    method: "GET",
    timeoutMs: 4000,
  })

  if (result.state !== "received" || !result.response.ok)
    return unavailableMapOrigin

  return (
    (await decodeJson(result.response, mapOriginRead)) ?? unavailableMapOrigin
  )
}
