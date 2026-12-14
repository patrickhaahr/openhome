// @vitest-environment happy-dom

import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { Body } from "@/components/training-body"
import {
  recoveryDay,
  type Measurement,
  type RecoveryDay,
  type TrainingState,
} from "@/lib/training"

let root: Root

let container: HTMLDivElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  container.remove()
  vi.unstubAllGlobals()
})

function emptyMeasurement(unit: string): Measurement {
  return { value: null, unit, source: null }
}

function makeRecoveryDay(steps: Measurement): RecoveryDay {
  return recoveryDay.parse({
    day: "2026-09-30",
    time_zone: "Europe/Copenhagen",
    sleep: {
      total: emptyMeasurement("min"),
      deep: emptyMeasurement("min"),
      rem: emptyMeasurement("min"),
      light: emptyMeasurement("min"),
      efficiency: emptyMeasurement("fraction"),
      disturbances: emptyMeasurement("count"),
      sessions: [],
    },
    resting_hr: { value: 50, unit: "beats/min", source: "my-whoop" },
    hrv_rmssd: { value: 62, unit: "ms", source: "my-whoop" },
    skin_temp_deviation: emptyMeasurement("degC"),
    respiratory_rate: emptyMeasurement("breaths/min"),
    spo2: emptyMeasurement("percent"),
    steps,
    derived_scores: {
      recovery: { value: 78, unit: "score_0_100", source: "my-whoop" },
      strain: { value: 35, unit: "score_0_100", source: "my-whoop" },
      rest: { value: 87, unit: "score_0_100", source: "openhome-derived" },
    },
    journal: [],
    noop: {
      imported_device_id: "my-whoop",
      computed_device_id: "my-whoop-computed",
      last_push_at: "2026-09-30T08:00:00+02:00",
      freshness: "confirmed",
      coverage: {
        daily_metrics: "covered",
        sleep_sessions: "covered",
        journal: "covered",
      },
    },
  })
}

const emptyTrends: TrainingState["trends"] = {
  hrv: { state: "unavailable", reason: "not-found" },
  resting_heart_rate: { state: "unavailable", reason: "not-found" },
  sleep_duration: { state: "unavailable", reason: "not-found" },
}

async function renderBody(
  steps: Measurement,
  missing = "Not recorded"
): Promise<HTMLElement> {
  const data = makeRecoveryDay(steps)

  await act(async () => {
    root.render(
      <Body data={data} week={[]} trends={emptyTrends} missing={missing} />
    )
  })

  const vital = Array.from(
    container.querySelectorAll<HTMLElement>('[data-slot="vital"]')
  ).find((element) => element.textContent.startsWith("Steps"))

  if (vital === undefined) throw new Error("Missing Steps vital")

  return vital
}

test("marks daily steps as estimated when sourced from openhome-motion-estimate and explains calibration", async () => {
  const vital = await renderBody({
    value: 8420,
    unit: "count",
    source: "openhome-motion-estimate",
  })

  expect(vital.querySelector('[data-gap="false"]')?.textContent).toBe("8,420")

  const badge = vital.querySelector('[data-slot="vital-estimated"]')

  expect(badge).not.toBeNull()
  expect(badge?.textContent).toContain("Estimated")
  expect(badge?.textContent).toContain("calibrated from typical activity")
  expect(badge?.getAttribute("title")).toContain(
    "calibrated from typical activity"
  )
})

test("renders recorded daily steps without an estimated marker", async () => {
  const vital = await renderBody({
    value: 8420,
    unit: "count",
    source: "my-whoop",
  })

  expect(vital.querySelector('[data-gap="false"]')?.textContent).toBe("8,420")
  expect(vital.querySelector('[data-slot="vital-estimated"]')).toBeNull()
  expect(vital.textContent).not.toContain("Estimated")
})

test("preserves actual zero daily steps for both recorded and estimated sources", async () => {
  const recorded = await renderBody({
    value: 0,
    unit: "count",
    source: "my-whoop",
  })

  expect(recorded.querySelector('[data-gap="false"]')?.textContent).toBe("0")
  expect(recorded.textContent).not.toContain("Not recorded")
  expect(recorded.querySelector('[data-slot="vital-estimated"]')).toBeNull()

  const estimated = await renderBody({
    value: 0,
    unit: "count",
    source: "openhome-motion-estimate",
  })

  expect(estimated.querySelector('[data-gap="false"]')?.textContent).toBe("0")
  expect(estimated.textContent).not.toContain("Not recorded")

  const badge = estimated.querySelector('[data-slot="vital-estimated"]')

  expect(badge).not.toBeNull()
  expect(badge?.getAttribute("title")).toContain(
    "calibrated from typical activity"
  )
})

test("preserves missing daily steps without marking them estimated", async () => {
  const unrecorded = await renderBody(
    { value: null, unit: "count", source: null },
    "Not recorded"
  )

  expect(unrecorded.querySelector('[data-gap="true"]')?.textContent).toBe(
    "Not recorded"
  )
  expect(unrecorded.querySelector('[data-slot="vital-estimated"]')).toBeNull()

  const unsynced = await renderBody(
    { value: null, unit: "count", source: "openhome-motion-estimate" },
    "Not synced or unavailable"
  )

  expect(unsynced.querySelector('[data-gap="true"]')?.textContent).toBe(
    "Not synced or unavailable"
  )
  expect(unsynced.querySelector('[data-slot="vital-estimated"]')).toBeNull()
})
