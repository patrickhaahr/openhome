import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { z } from "zod"
import { copenhagenDay } from "./calendar"
import {
  trainingSearch,
  type TrainingSearch,
  type TrainingState,
} from "./training"

export const getTraining = createServerFn({ method: "GET" })
  .validator(trainingSearch)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readTraining } = await import("./training.server")

    return readTraining(data)
  })

export const getRecoveryDays = createServerFn({ method: "GET" })
  .validator(z.object({ from: z.iso.date(), to: z.iso.date() }))
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readRecoveryDays } = await import("./training.server")

    return readRecoveryDays(data.from, data.to)
  })

export const getRecoveryToday = createServerFn({ method: "GET" }).handler(
  async () => {
    setResponseHeader("Cache-Control", "no-store")
    const { readRecoveryToday } = await import("./training.server")

    return readRecoveryToday()
  }
)

export async function loadTraining(
  search: TrainingSearch
): Promise<TrainingState> {
  try {
    return await getTraining({ data: search })
  } catch {
    const failure = { state: "unavailable", reason: "unreachable" } as const

    const today = copenhagenDay(new Date())

    return {
      day: search.day ?? today,
      today,
      recovery: failure,
      week: [],
      trends: {
        hrv: failure,
        resting_heart_rate: failure,
        sleep_duration: failure,
      },
      context: failure,
      detail: search.noop === undefined ? { state: "none" } : failure,
    }
  }
}
