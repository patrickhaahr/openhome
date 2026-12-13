// @vitest-environment happy-dom
// @vitest-environment-options {"settings":{"fetch":{"disableSameOriginPolicy":true}}}
import { copenhagenDay, shiftDay } from "@/lib/calendar"

import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { z } from "zod"
import { BodyProfile } from "@/components/body-profile"
import {
  bodyWeight,
  profile,
  type BodyMutation,
  type BodyRange,
  type BodyWeight,
} from "@/lib/body-profile"
import { readBodyProfile, writeBodyProfile } from "@/lib/body-profile.server"
import { startAxumFixture } from "./support/axum-fixture"

let fixture: Awaited<ReturnType<typeof startAxumFixture>>

let root: Root

let container: HTMLDivElement

let range: BodyRange

let mutationWork: Promise<BodyMutation | undefined>

let refreshWork: Promise<void>

let afterWrite: (() => void) | undefined

beforeEach(async () => {
  fixture = await startAxumFixture()
  vi.stubEnv("OPENHOME_API_URL", fixture.url)
  vi.stubEnv("API_KEY", "synthetic-dashboard-api-key")
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
  range = {}
  mutationWork = Promise.resolve(undefined)
  refreshWork = Promise.resolve()
  afterWrite = undefined
})

afterEach(async () => {
  await act(async () => root.unmount())
  container.remove()
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
  await fixture.stop()
})

async function api<T>(
  schema: z.ZodType<T>,
  path: string,
  json?: {
    height_cm?: number
    sex?: string
    hr_max_bpm?: number
    birth_date?: string
  }
): Promise<T> {
  const response = await fetch(`${fixture.url}${path}`, {
    method: json === undefined ? "GET" : "PATCH",
    headers: {
      Authorization: "Bearer synthetic-dashboard-api-key",
      "Content-Type": "application/json",
    },
    body: json === undefined ? null : JSON.stringify(json),
  })

  if (!response.ok) throw new Error(`${path} answered ${response.status}`)

  return schema.parse(await response.json())
}

async function render(history?: BodyWeight[]): Promise<void> {
  const data = await readBodyProfile(range)

  await act(async () => {
    root.render(
      <BodyProfile
        data={
          history && data.state === "available" ? { ...data, history } : data
        }
        range={range}
        change={(command) => {
          const work = writeBodyProfile(command).then((result) => {
            afterWrite?.()

            return result
          })

          mutationWork = work

          return work
        }}
        reload={() => {
          refreshWork = render()

          return refreshWork
        }}
        filter={(next) => {
          range = next
          refreshWork = render()

          return refreshWork
        }}
      />
    )
  })
}

function input(label: string): HTMLInputElement {
  const fieldLabel = Array.from(container.querySelectorAll("label")).find(
    (element) => element.textContent === label
  )

  const element = document.getElementById(fieldLabel?.htmlFor ?? "")

  if (!(element instanceof HTMLInputElement))
    throw new Error(`Missing input: ${label}`)

  return element
}

async function type(label: string, value: string): Promise<void> {
  await act(async () => {
    const field = input(label)
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value"
    )?.set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

function select(label: string): HTMLSelectElement {
  const fieldLabel = Array.from(container.querySelectorAll("label")).find(
    (element) => element.textContent === label
  )

  const element = document.getElementById(fieldLabel?.htmlFor ?? "")

  if (!(element instanceof HTMLSelectElement))
    throw new Error(`Missing select: ${label}`)

  return element
}

async function choose(label: string, value: string): Promise<void> {
  await act(async () => {
    const field = select(label)
    field.value = value
    field.dispatchEvent(new Event("change", { bubbles: true }))
  })
}

async function click(name: string): Promise<void> {
  const button = Array.from(container.querySelectorAll("button")).find(
    (element) => element.textContent === name
  )

  if (button === undefined) throw new Error(`Missing button: ${name}`)

  await act(async () => {
    button.click()
    await mutationWork
    await refreshWork
  })
}

test("configures the shared Profile, preserves concurrent untouched fields, and explicitly clears each value", async () => {
  await render()
  expect(container.textContent?.match(/Not configured/g)).toHaveLength(4)
  await click("Edit profile")
  await type("Height (cm)", "181,12345")
  expect(
    [...select("Sex (optional)").options].map((option) => option.text)
  ).toEqual(["Not set", "Male", "Female"])
  await choose("Sex (optional)", "female")
  await type("Maximum heart rate (bpm)", "190")
  await type("Birth date", "1994-05-17")
  await click("Save profile")

  expect(await api(profile, "/api/profile")).toEqual({
    height_cm: 181.12345,
    sex: "female",
    hr_max_bpm: 190,
    birth_date: "1994-05-17",
  })
  expect(container.textContent).toContain("Maximum heart rate190 max")
  expect(container.textContent).toContain("Birth date17 May 1994")
  expect(container.textContent).toContain("Profile saved to OpenHome.")

  await click("Edit profile")
  await api(profile, "/api/profile", { hr_max_bpm: 195 })
  await choose("Sex (optional)", "")
  await click("Save profile")
  expect(await api(profile, "/api/profile")).toEqual({
    height_cm: 181.12345,
    sex: null,
    hr_max_bpm: 195,
    birth_date: "1994-05-17",
  })

  await click("Edit profile")
  await type("Height (cm)", "")
  await type("Maximum heart rate (bpm)", "")
  await type("Birth date", "")
  await click("Save profile")
  expect(await api(profile, "/api/profile")).toEqual({
    height_cm: null,
    sex: null,
    hr_max_bpm: null,
    birth_date: null,
  })
  await render()
  expect(container.textContent?.match(/Not configured/g)).toHaveLength(4)
})

test("logs decimal-comma Body Weight, rejects duplicates without replacing stored values, and charts ranges ending today", async () => {
  await render()
  expect(container.textContent).toContain(
    "No body weight recorded in this date range."
  )

  const today = copenhagenDay(new Date())

  const [old, recent, latest] = [
    shiftDay(today, -200),
    shiftDay(today, -60),
    shiftDay(today, -5),
  ]

  for (const [date, weight] of [
    [recent, "75,125"],
    [old, "74,5"],
    [latest, "74,2"],
  ]) {
    if (date === undefined || weight === undefined)
      throw new Error("Missing synthetic value")
    await type("Weight date", date)
    await type("Body weight (kg)", weight)
    await click("Save body weight")
  }

  expect(
    Array.from(container.querySelectorAll("tbody tr")).map(
      (row) => row.textContent
    )
  ).toEqual([`${old}74.5 kg`, `${recent}75.125 kg`, `${latest}74.2 kg`])
  expect(
    container.querySelector('[data-slot="body-figure"]')?.textContent
  ).toBe(`Latest body weight, ${latest}: 74.2kg▼ Change since ${old}: 0.3 kg`)
  expect(
    container.querySelectorAll('[data-slot="weight-chart-dot"]')
  ).toHaveLength(3)
  await type("Body weight (kg)", "73")
  await click("Save body weight")
  expect(container.querySelector('[role="alert"]')?.textContent).toContain(
    "Body weight is already recorded for this date."
  )
  expect(input("Body weight (kg)").value).toBe("73")
  expect(
    (await api(bodyWeight.array(), "/api/body_weight")).map(
      ({ date, weight_kg }) => ({
        date,
        weight_kg,
      })
    )
  ).toEqual([
    { date: old, weight_kg: 74.5 },
    { date: recent, weight_kg: 75.125 },
    { date: latest, weight_kg: 74.2 },
  ])

  await click("1M")
  expect(range).toEqual({ from: shiftDay(today, -30), to: undefined })
  expect(container.querySelector("tbody")?.textContent).toBe(`${latest}74.2 kg`)
  expect(
    container.querySelector('[data-slot="body-range"][aria-pressed="true"]')
      ?.textContent
  ).toBe("1M")

  await click("3M")
  expect(container.querySelectorAll("tbody tr")).toHaveLength(2)

  await click("All")
  expect(container.querySelectorAll("tbody tr")).toHaveLength(3)
})

test("invalid fields keep drafts and stored values; API validation also remains authoritative", async () => {
  await api(profile, "/api/profile", {
    height_cm: 180.5,
    sex: "male",
    hr_max_bpm: 185,
  })
  await render()
  await click("Edit profile")
  await type("Height (cm)", "0")
  await click("Save profile")
  expect(document.activeElement).toBe(input("Height (cm)"))
  expect(container.textContent).toContain("Enter height in cm above zero")
  await type("Height (cm)", "181")
  await type("Maximum heart rate (bpm)", "241")
  await click("Save profile")
  expect(input("Height (cm)").value).toBe("181")
  expect(document.activeElement).toBe(input("Maximum heart rate (bpm)"))
  await type("Maximum heart rate (bpm)", "185")
  await type("Birth date", shiftDay(copenhagenDay(new Date()), 1))
  await click("Save profile")
  expect(document.activeElement).toBe(input("Birth date"))
  expect(container.textContent).toContain("not in the future")
  expect(await api(profile, "/api/profile")).toEqual({
    height_cm: 180.5,
    sex: "male",
    hr_max_bpm: 185,
    birth_date: null,
  })

  await type("Body weight (kg)", "0")
  await click("Save body weight")
  expect(container.textContent).toContain("Enter body weight in kg above zero.")
  expect(await api(bodyWeight.array(), "/api/body_weight")).toEqual([])
  expect(await writeBodyProfile({ kind: "profile", hr_max_bpm: 99 })).toEqual({
    state: "failed",
    reason: "invalid",
  })
  expect(
    await writeBodyProfile({
      kind: "weight",
      date: "2026-02-30",
      weight_kg: 75,
    })
  ).toEqual({ state: "failed", reason: "invalid" })
  expect(await api(profile, "/api/profile")).toEqual({
    height_cm: 180.5,
    sex: "male",
    hr_max_bpm: 185,
    birth_date: null,
  })
})

test("unavailable and unauthorized reads never masquerade as unconfigured data and recover on a new read", async () => {
  vi.stubEnv("API_KEY", "invalid-synthetic-key")
  await render()
  expect(container.textContent).toContain("OpenHome rejected the API key.")
  expect(container.textContent).not.toContain("Not configured")
  expect(container.textContent).not.toContain("No body weight recorded")

  vi.stubEnv("API_KEY", "synthetic-dashboard-api-key")
  await render()
  expect(container.textContent).toContain(
    "No body weight recorded in this date range."
  )
})

test("a failed read after saving weight preserves the active Profile draft and offers recovery with the write receipt", async () => {
  await render()
  await click("Edit profile")
  await type("Height (cm)", "182,75")
  await type("Body weight (kg)", "74,5")
  afterWrite = () => vi.stubEnv("API_KEY", "invalid-synthetic-key")
  await click("Save body weight")

  expect(container.textContent).toContain("Profile & weight unavailable")

  expect(container.textContent).toContain("Body weight saved to OpenHome.")

  vi.stubEnv("API_KEY", "synthetic-dashboard-api-key")
  afterWrite = undefined
  await render()
  expect(input("Height (cm)").value).toBe("182,75")
  await click("Save profile")
  expect(await api(profile, "/api/profile")).toMatchObject({
    height_cm: 182.75,
  })
  expect(
    (await api(bodyWeight.array(), "/api/body_weight")).map(
      (entry) => entry.weight_kg
    )
  ).toEqual([74.5])
})

test("a confirmed Profile save remains visible if its follow-up read is unavailable", async () => {
  await render()
  await click("Edit profile")
  await type("Maximum heart rate (bpm)", "180")
  afterWrite = () => vi.stubEnv("API_KEY", "invalid-synthetic-key")
  await click("Save profile")
  expect(container.textContent).toContain("Profile & weight unavailable")
  expect(container.textContent).toContain("Profile saved to OpenHome.")
  expect(await api(profile, "/api/profile")).toMatchObject({ hr_max_bpm: 180 })
})

test("shows a sex the targets cannot use instead of replacing it, and keeps it until changed", async () => {
  await api(profile, "/api/profile", { sex: "unspecified", height_cm: 180 })
  await render()
  await click("Edit profile")

  const sex = select("Sex (optional)")
  expect(sex.value).toBe("unspecified")
  expect([...sex.options].map((option) => option.text)).toEqual([
    "Not set",
    "Male",
    "Female",
    "“unspecified” (not used for targets)",
  ])

  await type("Height (cm)", "181")
  await click("Save profile")
  expect(await api(profile, "/api/profile")).toMatchObject({
    height_cm: 181,
    sex: "unspecified",
  })

  await click("Edit profile")
  await choose("Sex (optional)", "male")
  await click("Save profile")
  expect(await api(profile, "/api/profile")).toMatchObject({ sex: "male" })
})

test("uses one dated BF700 reading at a time and leaves manual weights separate", async () => {
  const composition = {
    measured_at: "2025-03-31T23:10:00Z",
    body_fat_pct: 19.8,
    body_water_pct: 55.2,
    muscle_pct: 40.1,
    bone_mass_kg: 3.15,
    impedance_ohm: 435,
    bmr_kcal_per_day: 1600,
    amr_kcal_per_day: 2300,
    bmi: 24.7,
    body_fat_kg: 16.3,
    body_water_kg: 45.5,
    muscle_kg: 33,
  }

  const manual = { id: 3, date: "2025-04-02", weight_kg: 82 }

  const history = bodyWeight.array().parse([
    {
      id: 1,
      date: "2025-03-31",
      weight_kg: 82.4,
      composition: {
        ...composition,
        measured_at: "2025-03-31T07:15:00Z",
        muscle_pct: null,
        muscle_kg: null,
        amr_kcal_per_day: null,
      },
    },
    { id: 2, date: "2025-04-01", weight_kg: 82.35, composition },
    manual,
  ])

  await render(history)

  const panel = container.querySelector(
    'section[aria-labelledby="body-composition-title"]'
  )

  const picker = select("Scale reading")
  expect(picker.options).toHaveLength(2)
  expect(picker.selectedOptions[0]?.textContent).toContain("1 Apr 2025, 01:10")

  for (const text of [
    "82.35 kg",
    "19.8 %",
    "55.2 %",
    "40.1 %",
    "3.15 kg",
    "435 Ω",
    "1,600 kcal/day",
    "2,300 kcal/day",
    "24.7",
    "Est. 16.3 kg",
    "Est. 45.5 kg",
    "Est. 33.0 kg",
  ])
    expect(panel?.textContent).toContain(text)
  await choose("Scale reading", "1")
  expect(panel?.textContent).toContain("82.4 kg")
  expect(panel?.textContent).toContain("Unavailable")
  expect(panel?.textContent).not.toContain("33.0 kg")
  expect(panel?.textContent).not.toContain("40.1 %")
  expect(panel?.textContent).not.toContain("2,300")
  await render([manual])
  expect(container.textContent).not.toContain("Body composition")
})
