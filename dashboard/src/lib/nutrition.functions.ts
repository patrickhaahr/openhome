import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { copenhagenDay } from "./calendar"
import {
  nutritionSearch,
  setGoalInput,
  type NutritionDayState,
  type NutritionSearch,
} from "./nutrition"
import {
  trendsChoice,
  type NutritionSummaryState,
  type TrendsChoice,
} from "./nutrition-trends"

export const getNutritionDay = createServerFn({ method: "GET" })
  .validator(nutritionSearch)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readNutritionDay } = await import("./nutrition.server")

    return readNutritionDay(data)
  })

export const saveNutritionGoal = createServerFn({ method: "POST" })
  .validator(setGoalInput)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { writeNutritionGoal } = await import("./nutrition.server")

    return writeNutritionGoal(data)
  })

export async function loadNutritionDay(
  search: NutritionSearch
): Promise<NutritionDayState> {
  try {
    return await getNutritionDay({ data: search })
  } catch {
    const today = copenhagenDay(new Date())

    return {
      day: search.day ?? today,
      today,
      state: "unavailable",
      reason: "unreachable",
    }
  }
}

export const getNutritionSummary = createServerFn({ method: "GET" })
  .validator(trendsChoice)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readNutritionSummary } = await import("./nutrition.server")

    return readNutritionSummary(data)
  })

export async function loadNutritionSummary(
  choice: TrendsChoice
): Promise<NutritionSummaryState> {
  try {
    return await getNutritionSummary({ data: choice })
  } catch {
    return {
      ...choice,
      today: copenhagenDay(new Date()),
      state: "unavailable",
      reason: "unreachable",
    }
  }
}
