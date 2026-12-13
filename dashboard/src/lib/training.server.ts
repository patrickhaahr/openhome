import "@tanstack/react-start/server-only"
import { copenhagenDay, shiftDay } from "./calendar"
import { createReader } from "./openhome.server"
import {
  metricTrend,
  noopWorkoutDetail,
  recoveryDay,
  recoveryPoint,
  trainingContext,
  stripDays,
  trendDays,
  type NoopSelection,
  type RecoveryDay,
  type TrendMetric,
  type TrainingRead,
  type TrainingFailure,
  type TrainingSearch,
  type TrainingState,
} from "./training"

const read = createReader((status): TrainingFailure => {
  if (status === 422) return "too-large"

  if (status === 404) return "not-found"

  if (status === 400 || status === 409) return "invalid"

  return "unavailable"
})

export function noopDetailPath(
  selection: NoopSelection
): `/api/${string}` | undefined {
  const safeSegment = (value: string) =>
    // oxlint-disable-next-line no-control-regex -- Axum rejects control characters in path identities.
    value !== "." && value !== ".." && !/[\u0000-\u001f\u007f]/.test(value)

  if (!safeSegment(selection.source) || !safeSegment(selection.sport))
    return undefined

  return `/api/training/noop-workouts/${encodeURIComponent(selection.source)}/${encodeURIComponent(selection.start)}/${encodeURIComponent(selection.sport)}`
}

function minDay(a: string, b: string): string {
  return a < b ? a : b
}

export async function readRecoveryDays(
  from: string,
  to: string
): Promise<TrainingState["week"]> {
  const days: string[] = []

  for (
    let next = from;
    next <= to && days.length < 90;
    next = shiftDay(next, 1)
  )
    days.push(next)

  const end = days.at(-1)

  if (end === undefined) return []

  const range = await read(
    `/api/training/recovery/${from}/${end}`,
    recoveryPoint.array()
  )

  if (range.state === "unavailable")
    return days.map((day) => ({ day, recovery: range }))

  const points = new Map(range.data.map((point) => [point.day, point]))

  return days.map((day) => {
    const data = points.get(day)

    return {
      day,
      recovery:
        data === undefined
          ? { state: "unavailable", reason: "not-found" }
          : { state: "available", data },
    }
  })
}

export async function readTraining(
  search: TrainingSearch
): Promise<TrainingState> {
  const today = copenhagenDay(new Date())
  const day = search.day ?? today
  const from = shiftDay(day, -6)
  const weekEnd = day >= today ? day : minDay(today, shiftDay(day, 13))
  const weekStart = shiftDay(weekEnd, 1 - stripDays)
  const selected = search.noop

  const detailPath =
    selected === undefined ? undefined : noopDetailPath(selected)

  const detail =
    selected === undefined
      ? Promise.resolve({ state: "none" } as const)
      : detailPath === undefined
        ? Promise.resolve({ state: "unavailable", reason: "invalid" } as const)
        : read(detailPath, noopWorkoutDetail, { route: "true" })

  const trendFrom = shiftDay(day, 1 - trendDays)

  const trend = (metric: TrendMetric) =>
    read(`/api/training/trends/${metric}/${trendFrom}/${day}`, metricTrend)

  const [week, recovery, hrv, restingHr, sleep, context, selectedDetail] =
    await Promise.all([
      readRecoveryDays(weekStart, weekEnd),
      read(`/api/training/days/${day}/recovery`, recoveryDay),
      trend("hrv"),
      trend("resting_heart_rate"),
      trend("sleep_duration"),
      read(`/api/training/context/${from}/${day}`, trainingContext),
      detail,
    ])

  return {
    day,
    today,
    recovery,
    week: week.map((entry) => (entry.day === day ? { day, recovery } : entry)),
    trends: { hrv, resting_heart_rate: restingHr, sleep_duration: sleep },
    context,
    detail: selectedDetail,
  }
}

export async function readRecoveryToday(): Promise<TrainingRead<RecoveryDay>> {
  return read(
    `/api/training/days/${copenhagenDay(new Date())}/recovery`,
    recoveryDay
  )
}
