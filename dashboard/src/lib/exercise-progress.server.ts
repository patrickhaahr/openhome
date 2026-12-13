import "@tanstack/react-start/server-only"
import { copenhagenDay } from "./calendar"
import {
  combinedProgress,
  periodBounds,
  type ProgressQuery,
  type ProgressSearch,
  type ProgressState,
} from "./exercise-progress"
import { exercise } from "./workout"
import { read } from "./workout.server"

export async function readProgress(
  search: ProgressSearch
): Promise<ProgressState> {
  const period = search.period ?? "4w"
  const requested = search.compare ?? []

  const library =
    requested.length === 0
      ? undefined
      : await read("/api/exercises", exercise.array())

  if (library?.state === "unavailable") return library

  const known = new Set(library?.data.map((entry) => entry.id))

  const compared = requested.filter((id) => known.has(id))

  const bounds = periodBounds({ period, today: copenhagenDay(new Date()) })

  const query: ProgressQuery =
    compared.length === 0
      ? bounds
      : { ...bounds, exercise_ids: compared.join(",") }

  const progress = await read(
    "/api/exercises/progress",
    combinedProgress,
    query
  )

  if (progress.state === "unavailable") return progress

  return {
    state: "available",
    period,
    progress: progress.data,
    compared,
  }
}
