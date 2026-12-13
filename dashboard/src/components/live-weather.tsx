import { useEffect, useState } from "react"
import { unavailableWeather, type WeatherRead } from "@/lib/weather"
import { pollWhileVisible } from "@/lib/poll-while-visible"

const retryMs = 60_000

export function LiveWeather({
  initial,
  readWeather,
  children,
}: {
  initial: WeatherRead
  readWeather: () => Promise<WeatherRead>
  children: (weather: WeatherRead) => React.ReactNode
}): React.ReactNode {
  const [snapshot, setSnapshot] = useState({ initial, weather: initial })

  if (snapshot.initial !== initial) {
    setSnapshot({ initial, weather: initial })
  }

  useEffect(() => {
    let latest = initial

    function update(next: WeatherRead = latest): void {
      latest =
        next.state === "fresh" &&
        Date.parse(next.forecast.valid_until) <= Date.now()
          ? { state: "stale", forecast: next.forecast }
          : next
      setSnapshot({ initial, weather: latest })
    }

    return pollWhileVisible(
      () => readWeather().catch(() => unavailableWeather),
      update,
      () =>
        latest.state === "fresh"
          ? Date.parse(latest.forecast.valid_until) - Date.now()
          : retryMs
    )
  }, [initial, readWeather])

  return children(snapshot.weather)
}
