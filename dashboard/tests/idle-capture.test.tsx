// @vitest-environment happy-dom

import { act } from "react"
import { expect, test } from "vitest"
import { IdleProvider } from "@/components/idle"
import { DWELL_MS, FADE_MS } from "@/components/idle-screen"
import {
  albumWall,
  captureMoment,
  mergedRead,
  mergedWall,
  photoRead,
} from "@/lib/photos"
import {
  advance,
  album,
  albumId,
  asset,
  fakeSources,
  fire,
  Page,
  render,
  settings,
  slides,
  slot,
  TIMEOUT,
} from "./support/idle-dom"

test("reads optional capture metadata without requiring it", () => {
  const read = photoRead.parse({
    state: "ready",
    photos: {
      album,
      assets: [asset(1), asset(2), asset(3)],
      metadata: {
        [asset(1)]: { taken_at: "2024-07-14T18:32:05", location: "Aarhus" },
        [asset(2)]: { taken_at: "yesterday", location: "  " },
      },
      page: 0,
      next_page: null,
    },
  })

  const wall = albumWall(read)

  expect(wall.state === "ready" ? wall.wall.items : []).toEqual([
    {
      album: albumId,
      asset: asset(1),
      takenAt: "2024-07-14T18:32:05",
      location: "Aarhus",
    },
    { album: albumId, asset: asset(2) },
    { album: albumId, asset: asset(3) },
  ])

  const merged = mergedWall(
    mergedRead.parse({
      state: "ready",
      photos: {
        photo_count: 1,
        items: [
          {
            album: albumId,
            asset: asset(4),
            taken_at: null,
            location: "Odense",
          },
        ],
        page: 0,
        next_page: null,
      },
    })
  )

  expect(merged.state === "ready" ? merged.wall.items : []).toEqual([
    { album: albumId, asset: asset(4), location: "Odense" },
  ])

  expect(captureMoment("2024-07-14T18:32:05")).toEqual({
    date: "14 July 2024",
    time: "18:32",
  })
  expect(captureMoment("2024-07-14T23:59")).toEqual({
    date: "14 July 2024",
    time: "23:59",
  })
})

const shots = new Map([
  [asset(1), { place: "Aarhus", time: "14 July 2024 · 18:32" }],
  [asset(2), { place: "Odense", time: undefined }],
  [asset(3), { place: undefined, time: undefined }],
])

function expectCaptionForFront(): string {
  const front = document.querySelector<HTMLImageElement>(
    '[data-slot="idle-slide"][data-front="true"] img'
  )

  const id = [...shots.keys()].find((key) => front?.src.includes(key) === true)

  if (id === undefined) throw new Error("No front photo")
  const shot = shots.get(id)
  expect(slot("idle-capture-place")?.textContent).toBe(shot?.place)
  expect(slot("idle-capture-time")?.textContent).toBe(shot?.time)

  if (shot?.place === undefined && shot?.time === undefined)
    expect(slot("idle-capture")).toBeNull()

  return id
}

test("the caption follows the front photo and hides fields it does not have", async () => {
  const sources = fakeSources(undefined, async () => ({
    state: "ready",
    wall: {
      items: [
        {
          album: albumId,
          asset: asset(1),
          takenAt: "2024-07-14T18:32:05",
          location: "Aarhus",
        },
        { album: albumId, asset: asset(2), location: "Odense" },
        { album: albumId, asset: asset(3) },
      ],
      page: 0,
      next: null,
      total: 3,
    },
  }))

  await render(
    <IdleProvider settings={settings} sources={sources}>
      <Page />
    </IdleProvider>
  )
  await advance(TIMEOUT)
  expect(slot("idle-capture")).toBeNull()

  const seen = new Set<string>()
  await act(async () => fire(slides()[0] ?? window, "load"))
  seen.add(expectCaptionForFront())

  for (const next of [1, 0]) {
    await advance(FADE_MS)
    await act(async () => fire(slides()[next] ?? window, "load"))
    await advance(DWELL_MS - FADE_MS)
    seen.add(expectCaptionForFront())
  }

  expect(seen.size).toBe(3)
})
