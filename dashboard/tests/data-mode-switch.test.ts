// @vitest-environment happy-dom
import { expect, test } from "vitest"
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
} from "@tanstack/react-router"
import { switchDataMode } from "@/components/data-mode"
import type { DataMode } from "@/lib/demo/data-mode"

function waitFor(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms))
}

test("after a switch to demo, a page loaded under live never shows its live data again", async () => {
  let mode: DataMode = "live"

  let openDemo = (): void => {}

  const demoGate = new Promise<void>((resolve) => {
    openDemo = resolve
  })

  const root = createRootRoute()

  const home = createRoute({
    getParentRoute: () => root,
    path: "/",
    loader: async () => {
      const loadedUnder = mode

      if (loadedUnder === "demo") await demoGate

      return loadedUnder
    },
  })

  const connection = createRoute({
    getParentRoute: () => root,
    path: "/connection",
  })

  const router = createRouter({
    routeTree: root.addChildren([home, connection]),
    history: createMemoryHistory({ initialEntries: ["/"] }),
    isServer: false,
  })

  await router.load()
  await router.navigate({ to: "/connection" })
  await router.load()
  expect(router.state.location.pathname).toBe("/connection")

  mode = "demo"
  void switchDataMode(router)

  const shown: unknown[] = []

  const sampler = setInterval(() => {
    for (const match of router.state.matches)
      if (match.routeId === "/") shown.push(match.loaderData)
  }, 1)

  const arriving = router.navigate({ to: "/" }).then(() => router.load())

  await waitFor(20)
  openDemo()
  await arriving
  await waitFor(20)
  clearInterval(sampler)

  expect(shown).not.toContain("live")
  expect(shown.at(-1)).toBe("demo")
})
