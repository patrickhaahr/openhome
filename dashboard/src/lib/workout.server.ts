import "@tanstack/react-start/server-only"
import { copenhagenDay, shiftDay } from "./calendar"
import { createReader } from "./openhome.server"
import { pairSessions } from "./session-log"
import { noopWorkoutDetail, noopLogEntry, type NoopLogEntry } from "./training"
import { noopDetailPath } from "./training.server"
import {
  historyStep,
  maxHistory,
  workoutDetail,
  type LogSession,
  type WorkoutFailure,
  type WorkoutSearch,
  type WorkoutState,
} from "./workout"

function reason(status: number): WorkoutFailure {
  if (status === 400) return "invalid"

  if (status === 422) return "missing-exercise"

  if (status === 404) return "not-found"

  return "unavailable"
}

export const read = createReader(reason)

function minDay(a: string, b: string): string {
  return a < b ? a : b
}

const rangeDays = 90

const minimumDays = 28

const concurrency = 8

async function inBatches<T, R>(
  items: ReadonlyArray<T>,
  work: (item: T) => Promise<R>
): Promise<R[]> {
  const results: R[] = []

  for (let at = 0; at < items.length; at += concurrency)
    results.push(
      ...(await Promise.all(items.slice(at, at + concurrency).map(work)))
    )

  return results
}

async function readStrapSessions(
  from: string,
  to: string
): Promise<NoopLogEntry[] | undefined> {
  const ranges: Array<{ from: string; to: string }> = []

  for (let end = to; end >= from; end = shiftDay(end, -rangeDays)) {
    const start = shiftDay(end, 1 - rangeDays)

    ranges.push({ from: start < from ? from : start, to: end })
  }

  const reads = await inBatches(ranges, (query) =>
    read("/api/training/noop-workouts", noopLogEntry.array(), query)
  )

  const sessions: NoopLogEntry[] = []

  for (const result of reads) {
    if (result.state === "unavailable") return undefined
    sessions.push(...result.data)
  }

  return sessions
}

export async function readWorkouts(
  search: WorkoutSearch
): Promise<WorkoutState> {
  const shown = search.shown ?? historyStep

  const history = await read("/api/workouts", workoutDetail.array(), {
    limit: String(shown + 1),
  })

  if (history.state === "unavailable") return history

  const hasOlder = history.data.length > shown && shown < maxHistory

  const workouts = history.data.slice(0, shown)

  const today = copenhagenDay(new Date())
  const oldest = workouts.reduce((day, entry) => minDay(day, entry.date), today)

  const from = hasOlder
    ? oldest
    : minDay(oldest, shiftDay(today, 1 - minimumDays))

  const summaries = await readStrapSessions(from, today)

  const paired = pairSessions(workouts, summaries ?? [])

  const sessions = await inBatches(
    paired,
    async ({ day, workout, strap }): Promise<LogSession> => {
      if (strap === undefined)
        return { day, workout, strap, key: `workout-${workout.id}` }

      const { detail, ...summary } = strap

      const path =
        workout === undefined && detail?.has_route === true
          ? noopDetailPath(summary)
          : undefined

      const map =
        path === undefined
          ? undefined
          : await read(path, noopWorkoutDetail, { route: "true" })

      return {
        day,
        workout,
        key: `strap-${summary.source}-${summary.start}-${summary.sport}`,
        strap: {
          summary,
          detail: map?.state === "available" ? map.data : (detail ?? undefined),
        },
      }
    }
  )

  return {
    state: "available",
    sessions,
    hasOlder,
    strap: summaries === undefined ? "unavailable" : "read",
  }
}
