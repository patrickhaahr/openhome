// @vitest-environment happy-dom

import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, test, vi } from "vitest"
import { LiveDepartures } from "@/components/live-departures"
import { upcomingDepartures, type DeparturesRead } from "@/lib/departures"

const board: DeparturesRead = {
  state: "available",
  board: {
    stop: { id: 1000, name: "Amagerhallen" },
    fetched_at: "2026-11-30T21:50:00Z",
    departures: [
      {
        line: "34",
        destination: "Vestamager",
        planned_at: "2026-11-30T21:51:00Z",
        expected_at: "2026-11-30T21:51:30Z",
      },
      {
        line: "32",
        destination: "Ørestad St.",
        planned_at: "2026-11-30T21:58:00Z",
        expected_at: "2026-11-30T21:58:00Z",
      },
    ],
  },
}

function lines(read: DeparturesRead, now: Date): string {
  return read.state === "available"
    ? upcomingDepartures(read.board, now)
        .map((departure) => departure.line)
        .join(",")
    : read.state
}

function hide(hidden: boolean): void {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    value: hidden ? "hidden" : "visible",
  })
  document.dispatchEvent(new Event("visibilitychange"))
}

test("re-reads on each minute while visible, drops departed buses, keeps the board through a failed read and pauses while hidden", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.useFakeTimers()
  vi.setSystemTime(new Date("2026-11-30T21:50:20Z"))
  let reads = 0
  let answer: DeparturesRead = board

  const readDepartures = (): Promise<DeparturesRead> => {
    reads += 1

    return Promise.resolve(answer)
  }

  const container = document.createElement("div")
  const root = createRoot(container)

  try {
    await act(async () => {
      root.render(
        <LiveDepartures
          initial={board}
          openedAt="2026-11-30T21:50:20Z"
          readDepartures={readDepartures}
        >
          {lines}
        </LiveDepartures>
      )
    })
    expect(container.textContent).toBe("34,32")
    expect(reads).toBe(0)

    await act(async () => {
      await vi.advanceTimersByTimeAsync(40_000)
    })
    expect(reads).toBe(1)
    expect(container.textContent).toBe("34,32")

    answer = { state: "unavailable", reason: "provider-unavailable" }
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60_000)
    })
    expect(reads).toBe(2)
    expect(container.textContent).toBe("32")

    await act(async () => {
      hide(true)
      await vi.advanceTimersByTimeAsync(3_600_000)
    })
    expect(reads).toBe(2)

    await act(async () => {
      hide(false)
    })
    expect(reads).toBe(3)
    expect(container.textContent).toBe("unavailable")
  } finally {
    await act(async () => {
      root.unmount()
    })
    vi.useRealTimers()
    vi.unstubAllGlobals()
    Object.defineProperty(document, "visibilityState", {
      configurable: true,
      value: "visible",
    })
  }
})
