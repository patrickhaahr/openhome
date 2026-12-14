// @vitest-environment happy-dom

import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { AdguardPanel } from "@/components/adguard-panel"
import {
  adguardFailure,
  protectionOf,
  type AdguardAction,
  type AdguardFailure,
  type AdguardRead,
  type Protection,
} from "@/lib/adguard"

const NOW = new Date("2026-06-01T10:00:00Z")

let container: HTMLDivElement

let root: Root

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] })
  vi.setSystemTime(NOW)
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => {
    root.unmount()
  })
  container.remove()
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

function seen(protection: Protection, at = new Date()): AdguardRead {
  return {
    state: "available",
    snapshot: {
      protection,
      version: "v0.107.0",
      checkedAt: at.toISOString(),
    },
  }
}

function failed(reason: AdguardFailure): AdguardRead {
  return { state: "unavailable", reason, checkedAt: new Date().toISOString() }
}

async function render({
  initial,
  reads,
  change = async () => seen({ state: "on" }),
}: {
  initial: AdguardRead
  reads: () => AdguardRead | Promise<AdguardRead>
  change?: (action: AdguardAction) => Promise<AdguardRead>
}): Promise<{ readCount: () => number; actions: AdguardAction[] }> {
  let count = 0
  const actions: AdguardAction[] = []

  const rootRoute = createRootRoute({
    component: () => (
      <AdguardPanel
        initial={initial}
        read={async () => {
          count += 1

          return reads()
        }}
        change={async (action) => {
          actions.push(action)

          return change(action)
        }}
      />
    ),
  })

  const router = createRouter({
    routeTree: rootRoute,
    history: createMemoryHistory({ initialEntries: ["/server"] }),
  })

  await act(async () => {
    root.render(<RouterProvider router={router} />)
  })
  await act(async () => {
    await router.load()
  })

  return { readCount: () => count, actions }
}

const status = (): HTMLElement | null =>
  container.querySelector("[data-slot=adguard-status]")

const button = (name: string): HTMLButtonElement => {
  const found = [...container.querySelectorAll("button")].find(
    (element) => element.textContent?.trim() === name
  )

  if (found === undefined) throw new Error(`No button ${name}`)

  return found
}

const announcement = (): string =>
  container.querySelector("[role=status]")?.textContent ?? ""

test("reads upstream protection from the AdGuard status payload", () => {
  const at = new Date("2026-06-01T10:00:00Z")

  expect(
    protectionOf(
      {
        protection_enabled: true,
        protection_disabled_duration: 0,
        version: "x",
        running: true,
      },
      at
    )
  ).toEqual({ state: "on" })
  expect(
    protectionOf(
      {
        protection_enabled: false,
        protection_disabled_duration: 600_000,
        version: "x",
        running: true,
      },
      at
    )
  ).toEqual({ state: "paused", until: "2026-06-01T10:10:00.000Z" })
  expect(
    protectionOf(
      {
        protection_enabled: false,
        protection_disabled_duration: 0,
        version: "x",
        running: true,
      },
      at
    )
  ).toEqual({ state: "off" })
  expect(
    protectionOf(
      {
        protection_enabled: true,
        protection_disabled_duration: 0,
        version: "x",
        running: false,
      },
      at
    )
  ).toEqual({ state: "stopped" })
  expect(adguardFailure(503, "AdGuard is not configured")).toBe(
    "not-configured"
  )
  expect(adguardFailure(503)).toBe("unavailable")
  expect(adguardFailure(500)).toBe("upstream-failed")
})

test("shows observed protection and confirms a pause only from AdGuard's answer", async () => {
  let release: ((read: AdguardRead) => void) | undefined

  const { actions } = await render({
    initial: seen({ state: "on" }),
    reads: () => seen({ state: "on" }),
    change: () =>
      new Promise((resolve) => {
        release = resolve
      }),
  })

  expect(status()?.dataset["protection"]).toBe("on")
  expect(container.textContent).toContain("Ads and trackers are blocked")

  await act(async () => button("1 hour").click())

  expect(actions).toEqual([{ action: "pause", minutes: 60 }])
  expect(button("1 hour").dataset["outcome"]).toBe("pending")
  expect(button("Turn off").disabled).toBe(true)
  expect(status()?.dataset["protection"]).toBe("on")
  expect(announcement()).toContain("Asking AdGuard to pause for 1 hour")

  await act(async () =>
    release?.(seen({ state: "paused", until: "2026-06-01T11:00:00.000Z" }))
  )

  expect(status()?.dataset["protection"]).toBe("paused")
  expect(button("Resume now").disabled).toBe(false)
  expect(announcement()).toContain("AdGuard confirms protection is paused")
})

test("a failed action keeps the observed state, explains it and re-reads AdGuard", async () => {
  const { readCount } = await render({
    initial: seen({ state: "on" }),
    reads: () => seen({ state: "on" }),
    change: async () => failed("upstream-failed"),
  })

  await act(async () => button("Turn off").click())

  expect(readCount()).toBe(1)
  expect(status()?.dataset["protection"]).toBe("on")
  expect(container.querySelector("[role=alert]")?.textContent).toContain(
    "Could not turn protection off"
  )
  expect(button("Turn off").dataset["outcome"]).toBe("failed")
  expect(button("Turn off").disabled).toBe(false)
})

test("missing setup shows an unknown state with recovery, never a guessed status", async () => {
  let next: AdguardRead = failed("not-configured")
  await render({ initial: failed("not-configured"), reads: () => next })

  expect(status()).toBeNull()
  expect(container.textContent).toContain("Unknown")
  expect(container.textContent).toContain("AdGuard is not configured")
  expect(container.querySelector("a[href='/connection']")).not.toBeNull()

  next = seen({ state: "off" })
  await act(async () => button("Check again").click())

  expect(status()?.dataset["protection"]).toBe("off")
  expect(button("Turn on").disabled).toBe(false)
})

test("a lost read keeps the last confirmed state as stale and pauses actions", async () => {
  let next: AdguardRead = failed("unreachable")
  await render({ initial: seen({ state: "on" }), reads: () => next })

  await act(async () => {
    await vi.advanceTimersByTimeAsync(20_000)
  })

  expect(status()?.dataset["stale"]).toBe("true")
  expect(container.textContent).toContain("Last confirmed")
  expect(container.textContent).toContain("OpenHome is unreachable")
  expect(button("Turn off").disabled).toBe(true)

  next = seen({ state: "on" })
  await act(async () => {
    await vi.advanceTimersByTimeAsync(20_000)
  })

  expect(status()?.dataset["stale"]).toBe("false")
  expect(button("Turn off").disabled).toBe(false)
})

test("pause expiry asks AdGuard instead of assuming protection resumed", async () => {
  let next: AdguardRead = seen({
    state: "paused",
    until: "2026-06-01T10:05:00.000Z",
  })

  const { readCount } = await render({
    initial: seen({ state: "paused", until: "2026-06-01T10:05:00.000Z" }),
    reads: () => next,
  })

  expect(container.textContent).toContain("turns protection back on at")

  await act(async () => {
    await vi.advanceTimersByTimeAsync(5 * 60_000 + 2000)
  })

  expect(status()?.dataset["protection"]).toBe("paused")
  expect(container.textContent).toContain("Waiting for AdGuard to confirm")

  next = seen({ state: "on" })
  const before = readCount()
  await act(async () => {
    await vi.advanceTimersByTimeAsync(20_000)
  })

  expect(readCount()).toBeGreaterThan(before)
  expect(status()?.dataset["protection"]).toBe("on")
})

test("a poll started before a change cannot undo the confirmed result", async () => {
  let release: ((read: AdguardRead) => void) | undefined
  await render({
    initial: seen({ state: "on" }),
    reads: () =>
      new Promise<AdguardRead>((resolve) => {
        release = resolve
      }),
    change: async () => seen({ state: "off" }),
  })
  await act(async () => {
    await vi.advanceTimersByTimeAsync(20_000)
  })
  expect(release).toBeDefined()
  await act(async () => button("Turn off").click())
  expect(status()?.dataset["protection"]).toBe("off")
  await act(async () => release?.(seen({ state: "on" })))
  expect(status()?.dataset["protection"]).toBe("off")
  expect(button("Check AdGuard now").disabled).toBe(false)
})

test("route revalidation retires the old status and recovers after an outage", async () => {
  let response = seen({ state: "off" })
  const route = createRootRoute({ loader: () => response })
  route.options.component = function Guard() {
    return (
      <AdguardPanel
        initial={route.useLoaderData()}
        read={async () => response}
        change={async () => response}
      />
    )
  }

  const router = createRouter({
    routeTree: route,
    history: createMemoryHistory({ initialEntries: ["/"] }),
    isServer: false,
  })

  await router.load()
  await act(async () => root.render(<RouterProvider router={router} />))
  expect(status()?.dataset["protection"]).toBe("off")

  response = failed("upstream-failed")
  await act(async () => router.invalidate({ sync: true }))
  expect(status()?.dataset["stale"]).toBe("true")
  expect(button("Turn on").disabled).toBe(true)

  response = seen({ state: "on" })
  await act(async () => router.invalidate({ sync: true }))
  expect(status()?.dataset["protection"]).toBe("on")
  expect(button("Turn off").disabled).toBe(false)
})

test("a successful request with unchanged protection is not a confirmed change", async () => {
  await render({
    initial: seen({ state: "on" }),
    reads: () => seen({ state: "on" }),
    change: async () => seen({ state: "on" }),
  })
  await act(async () => button("Turn off").click())
  expect(status()?.dataset["protection"]).toBe("on")
  expect(container.querySelector("[role=alert]")?.textContent).toContain(
    "Could not turn protection off"
  )
  expect(button("Turn off").disabled).toBe(false)
})
