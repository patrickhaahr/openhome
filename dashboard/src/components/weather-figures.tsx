import { createElement } from "react"
import { CloudIcon } from "@phosphor-icons/react/dist/csr/Cloud"
import { CloudFogIcon } from "@phosphor-icons/react/dist/csr/CloudFog"
import { CloudLightningIcon } from "@phosphor-icons/react/dist/csr/CloudLightning"
import { CloudRainIcon } from "@phosphor-icons/react/dist/csr/CloudRain"
import { CloudSnowIcon } from "@phosphor-icons/react/dist/csr/CloudSnow"
import { CloudSunIcon } from "@phosphor-icons/react/dist/csr/CloudSun"
import { QuestionIcon } from "@phosphor-icons/react/dist/csr/Question"
import { SunIcon } from "@phosphor-icons/react/dist/csr/Sun"
import type { Icon } from "@phosphor-icons/react/dist/lib/types"
import { oneDecimal } from "@/lib/number-format"
import type { WeatherRead } from "@/lib/weather"

export type Days = Extract<WeatherRead, { state: "fresh" }>["forecast"]["days"]

const weekday = new Intl.DateTimeFormat("en-GB", {
  timeZone: "Europe/Copenhagen",
  weekday: "short",
})

export function value(amount: number | null | undefined, unit: string): string {
  return amount === null || amount === undefined
    ? "Unavailable"
    : `${oneDecimal.format(amount)} ${unit}`
}

export function Measure({
  amount,
  unit,
}: {
  amount: number | null | undefined
  unit: string
}): React.JSX.Element {
  if (amount === null || amount === undefined)
    return (
      <span
        data-gap="true"
        className="text-gap-hidden! before:text-gap-small before:text-muted-ink before:content-(--gap-dash)"
      >
        Unavailable
      </span>
    )

  return (
    <>
      {oneDecimal.format(amount)}{" "}
      <span className="align-baseline text-unit tracking-normal">{unit}</span>
    </>
  )
}

const glyphs: readonly (readonly [from: number, to: number, glyph: Icon])[] = [
  [0, 1, SunIcon],
  [2, 2, CloudSunIcon],
  [3, 3, CloudIcon],
  [45, 45, CloudFogIcon],
  [48, 48, CloudFogIcon],
  [51, 67, CloudRainIcon],
  [71, 77, CloudSnowIcon],
  [80, 82, CloudRainIcon],
  [85, 86, CloudSnowIcon],
  [95, 99, CloudLightningIcon],
]

export function WeatherGlyph({
  code,
  size,
  className,
}: {
  code: number | null
  size: number
  className?: string
}): React.JSX.Element {
  const match = glyphs.find(
    ([from, to]) => code !== null && code >= from && code <= to
  )

  return createElement(match?.[2] ?? QuestionIcon, {
    size,
    className,
    "aria-hidden": true,
  })
}

export function degrees(celsius: number | null | undefined): string {
  return celsius === null || celsius === undefined
    ? "–"
    : `${Math.round(celsius)}°`
}

export function weekdayName(date: string): string {
  return weekday.format(new Date(`${date}T12:00:00Z`)).replace(".", "")
}

export function percent(share: number): string {
  return `${share * 100}%`
}
