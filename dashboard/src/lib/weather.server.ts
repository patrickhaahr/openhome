import "@tanstack/react-start/server-only"
import { decodeJson, requestOpenHome } from "./openhome.server"
import { unavailableWeather, weatherRead, type WeatherRead } from "./weather"

export async function readWeather(): Promise<WeatherRead> {
  const result = await requestOpenHome({
    path: "/api/weather",
    method: "GET",
    timeoutMs: 7000,
  })

  if (result.state !== "received" || !result.response.ok)
    return unavailableWeather

  return (await decodeJson(result.response, weatherRead)) ?? unavailableWeather
}
