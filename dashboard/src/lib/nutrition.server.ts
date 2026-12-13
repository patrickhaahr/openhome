import "@tanstack/react-start/server-only"
import { z } from "zod"
import { copenhagenDay, shiftDay } from "./calendar"
import {
  imageFailure,
  readImage,
  createReader,
  decodeJson,
  requestOpenHome,
} from "./openhome.server"
import {
  foodDatabaseUnavailable,
  nutritionDay,
  nutritionGoal,
  type GoalMutation,
  type NutritionDayState,
  type NutritionFailure,
  type NutritionGoal,
  type NutritionSearch,
  type SetGoalInput,
} from "./nutrition"
import {
  nutritionSummary,
  type NutritionSummaryState,
  type TrendsChoice,
} from "./nutrition-trends"

function reason(status: number): NutritionFailure {
  if (status === 400 || status === 404 || status === 422) return "invalid"

  return "unavailable"
}

const read = createReader(reason)

export async function readNutritionDay(
  search: NutritionSearch
): Promise<NutritionDayState> {
  const today = copenhagenDay(new Date())
  const day = search.day ?? today

  const [result, goal] = await Promise.all([
    requestOpenHome({
      path: `/api/nutrition/days/${day}`,
      method: "GET",
      timeoutMs: 5000,
    }),
    readNutritionGoal(),
  ])

  if (result.state !== "received")
    return { day, today, state: "unavailable", reason: result.state }
  const { response } = result
  const body: unknown = await response.json().catch(() => undefined)

  if (response.status === 503) {
    const unavailable = foodDatabaseUnavailable.safeParse(body)

    if (unavailable.success)
      return {
        day,
        today,
        state: "food-database-unavailable",
        database: unavailable.data.state,
      }
  }

  if (!response.ok)
    return { day, today, state: "unavailable", reason: reason(response.status) }
  const parsed = nutritionDay.safeParse(body)

  return parsed.success
    ? { day, today, state: "available", data: parsed.data, goal }
    : { day, today, state: "unavailable", reason: "unavailable" }
}

export async function readNutritionSummary(
  choice: TrendsChoice
): Promise<NutritionSummaryState> {
  const today = copenhagenDay(new Date())

  const result = await read(
    "/api/nutrition/summary",
    nutritionSummary,
    {
      from: shiftDay(today, 1 - choice.range),
      to: today,
      aggregation: choice.by,
    },
    10000
  )

  return { ...choice, today, ...result }
}

async function readNutritionGoal(): Promise<NutritionGoal | null> {
  const result = await read("/api/nutrition/goal", nutritionGoal)

  return result.state === "available" ? result.data : null
}

export async function writeNutritionGoal(
  input: SetGoalInput
): Promise<GoalMutation> {
  const result = await requestOpenHome({
    path: "/api/nutrition/goal",
    method: "PUT",
    json: input,
    timeoutMs: 5000,
  })

  if (result.state !== "received")
    return { state: "failed", reason: result.state }
  const { response } = result

  if (!response.ok) return { state: "failed", reason: reason(response.status) }
  const goal = await decodeJson(response, nutritionGoal)

  return goal === undefined
    ? { state: "failed", reason: "unavailable" }
    : { state: "saved", goal }
}

const mealPhotoInput = z.object({
  photo: z.uuid(),
  size: z.enum(["photo", "thumbnail"]),
})

export async function readMealPhoto(input: {
  photo: string
  size: string
}): Promise<Response> {
  const parsed = mealPhotoInput.safeParse(input)

  if (!parsed.success) return imageFailure(404)
  const { photo, size } = parsed.data

  return readImage({
    path:
      size === "photo"
        ? `/api/nutrition/meal-photos/${photo}`
        : `/api/nutrition/meal-photos/${photo}/thumbnail`,
    types: ["image/avif"],
    limit: 5 * 1024 * 1024,
    cacheControl: "private, max-age=31536000, immutable",
  })
}
