import { expect, test } from "vitest"
import { shiftDay } from "@/lib/calendar"
import { noopLogEntry, recoveryDay } from "@/lib/training"
import { loadSnapshot } from "@/lib/demo/demo.server"
import { answerFromSnapshot } from "@/lib/demo/snapshot"
import { workoutDetail } from "@/lib/workout"

const snapshot = await loadSnapshot()

test("the recorded snapshot parses", () => {
  expect(Object.keys(snapshot.responses).length).toBeGreaterThan(100)
})

test.each([0, 1, 9, 400])(
  "the home recovery glance is dated %i days after the capture",
  (later) => {
    const today = shiftDay(snapshot.capturedOn, later)

    const reply = answerFromSnapshot(
      snapshot,
      { path: `/api/training/days/${today}/recovery`, query: {} },
      today
    )

    expect(reply.state).toBe("found")

    const day = recoveryDay.parse(reply.state === "found" ? reply.body : null)

    expect(day.day).toBe(today)
    expect(day.derived_scores.recovery.value).not.toBeNull()
    expect(day.sleep.sessions[0]?.end.slice(0, 10)).toBe(today)

    const history = answerFromSnapshot(
      snapshot,
      {
        path: `/api/training/recovery/${shiftDay(today, -27)}/${today}`,
        query: {},
      },
      today
    )

    const points =
      history.state === "found" && Array.isArray(history.body)
        ? history.body
        : []

    expect(points).toHaveLength(28)
    expect(points.at(-1)).toEqual({
      day: today,
      skin_temp_deviation: day.skin_temp_deviation,
      respiratory_rate: day.respiratory_rate,
      steps: day.steps,
      derived_scores: day.derived_scores,
    })
  }
)

test("the newest workout in the log is never dated after today", () => {
  const today = shiftDay(snapshot.capturedOn, 3)

  const reply = answerFromSnapshot(
    snapshot,
    { path: "/api/workouts", query: { limit: "21" } },
    today
  )

  const log = workoutDetail
    .array()
    .parse(reply.state === "found" ? reply.body : null)

  expect(log[0]?.date).toBe(today)

  const straps = answerFromSnapshot(
    snapshot,
    {
      path: "/api/training/noop-workouts",
      query: { from: log.at(-1)?.date ?? today, to: today },
    },
    today
  )

  const sessions = noopLogEntry
    .array()
    .parse(straps.state === "found" ? straps.body : null)

  expect(sessions.at(-1)?.start.slice(0, 10)).toBe(today)
  expect(sessions.some((session) => session.detail?.has_route === true)).toBe(
    true
  )
  expect(sessions.every((session) => session.detail?.route === undefined)).toBe(
    true
  )
})
