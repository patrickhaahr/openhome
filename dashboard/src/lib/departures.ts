import { z } from "zod"

export const demoStop = 1000

export const departureRows = 5

const instant = z.iso.datetime({ offset: true })

const departure = z.object({
  line: z.string().min(1),
  destination: z.string(),
  planned_at: instant,
  expected_at: instant,
})

const board = z.object({
  stop: z.object({
    id: z.number().int().nonnegative(),
    name: z.string().nullable(),
  }),
  fetched_at: instant,
  departures: z.array(departure),
})

export const departuresRead = z.discriminatedUnion("state", [
  z.object({ state: z.literal("available"), board }),
  z.object({
    state: z.literal("unavailable"),
    reason: z.enum(["missing-configuration", "provider-unavailable"]),
  }),
])

export type DeparturesRead = z.infer<typeof departuresRead>

export type DepartureBoard = Extract<
  DeparturesRead,
  { state: "available" }
>["board"]

export type Departure = DepartureBoard["departures"][number]

export const unavailableDepartures: DeparturesRead = {
  state: "unavailable",
  reason: "provider-unavailable",
}

const minuteMs = 60_000

export function upcomingDepartures(
  board: DepartureBoard,
  now: Date
): readonly Departure[] {
  return board.departures
    .filter((departure) => Date.parse(departure.expected_at) >= now.getTime())
    .sort(
      (left, right) =>
        Date.parse(left.expected_at) - Date.parse(right.expected_at)
    )
    .slice(0, departureRows)
}

const clockMinute = (instant: number): number => Math.floor(instant / minuteMs)

export function minutesUntil(departure: Departure, now: Date): number {
  return Math.max(
    0,
    clockMinute(Date.parse(departure.expected_at)) - clockMinute(now.getTime())
  )
}

export function delayMinutes(departure: Departure): number {
  return Math.round(
    (Date.parse(departure.expected_at) - Date.parse(departure.planned_at)) /
      minuteMs
  )
}
