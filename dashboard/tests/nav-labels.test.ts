// @vitest-environment happy-dom

import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import {
  createMemoryHistory,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { features } from "@/lib/features"
import { navLabelsFromCookies, navLayoutFromCookies } from "@/lib/nav-layout"
import { Route as ConnectionRoute } from "@/routes/connection"
import { Route as IntegrationsRoute } from "@/routes/settings.integrations"
import { operation } from "@/lib/integrations"
import { routeTree } from "@/routeTree.gen"

const originalLoader = ConnectionRoute.options.loader

let root: Root

const labels = features.map((feature) => feature.label)

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  ConnectionRoute.options.loader = () =>
    Promise.resolve({
      state: "connected" as const,
      checkedAt: "2026-10-17T10:00:00.000Z",
    })
  document.cookie = "openhome-nav=; Path=/; Max-Age=0"
  document.cookie = "openhome-nav-labels=; Path=/; Max-Age=0"
  root = createRoot(document)
})

afterEach(() => {
  act(() => root.unmount())

  if (originalLoader !== undefined)
    ConnectionRoute.options.loader = originalLoader

  document.cookie = "openhome-nav=; Path=/; Max-Age=0"
  document.cookie = "openhome-nav-labels=; Path=/; Max-Age=0"
  vi.unstubAllGlobals()
})

async function open(): Promise<void> {
  const history = createMemoryHistory({ initialEntries: ["/connection"] })
  const router = createRouter({ routeTree, history, isServer: false })

  await router.load()
  await act(async () => {
    root.render(createElement(RouterProvider, { router }))
  })
}

function names(selector: string): Array<string | null> {
  const links = [...document.querySelectorAll<HTMLAnchorElement>(selector)]

  for (const link of links)
    for (const glyph of link.querySelectorAll("svg"))
      expect(glyph.getAttribute("aria-hidden")).toBe("true")

  return links.map((link) => link.textContent)
}

function press(group: string, option: string): void {
  const button = [
    ...document.querySelectorAll<HTMLButtonElement>(
      `[role="group"][aria-label="${group}"] button`
    ),
  ].find((candidate) => candidate.textContent === option)

  if (button === undefined) throw new Error(`Expected ${option} in ${group}`)

  act(() => button.click())
}

const shell = (): HTMLElement =>
  document.querySelector<HTMLElement>('[data-slot="shell"]')!

test("icon tabs keep every word as the accessible name, in the top bar and the sidebar", async () => {
  document.cookie = "openhome-nav-labels=icons; Path=/"
  await open()

  expect(shell().dataset.labels).toBe("icons")
  expect(names('[data-slot="topnav"] a')).toEqual(labels)

  act(() => root.unmount())
  root = createRoot(document)
  document.cookie = "openhome-nav=side; Path=/"
  await open()

  expect(shell().dataset.nav).toBe("side")
  expect(names('[data-slot="rail-nav"] a')).toEqual(labels)
})

test("the Connection page switches the layout and the top bar's labels and remembers both", async () => {
  await open()

  expect(shell().dataset.nav).toBe("top")
  expect(shell().dataset.labels).toBe("words")

  press("Top bar tabs", "Both")
  expect(shell().dataset.labels).toBe("both")
  expect(navLabelsFromCookies(document.cookie)).toBe("both")
  expect(names('[data-slot="topnav"] a')).toEqual(labels)

  press("Navigation", "Sidebar")
  expect(shell().dataset.nav).toBe("side")
  expect(document.querySelector('[data-slot="topbar"]')).toBeNull()
  expect(navLayoutFromCookies(document.cookie)).toBe("side")
})

test("Settings verifies the selected member and locks integration controls when changing member", async () => {
  const alex = { id: "02677ccf-f4e7-4aeb-93fd-5d011d1bec4e", name: "Alex" }
  const robin = { id: "54677ccf-f4e7-4aeb-93fd-5d011d1bec4e", name: "Robin" }
  const loader = IntegrationsRoute.options.loader
  IntegrationsRoute.options.loader = () =>
    Promise.resolve({ state: "available" as const, data: [alex, robin] })
  let verified = false

  const requests = vi
    .spyOn(globalThis, "fetch")
    .mockImplementation(async (input, init) => {
      if (input !== "/settings/integrations/manage")
        return new Response(null, { status: 404 })
      const command = operation.parse(await new Response(init?.body).json())

      if (command.action === "verify")
        verified = command.owner === alex.id && command.code === "fixture-code"

      if (command.action === "lock") verified = false

      if (command.action !== "status")
        return Response.json({ ok: true, data: {} })

      if (!verified || command.owner !== alex.id)
        return Response.json({ ok: false, reason: "verification" })

      return Response.json({
        ok: true,
        data: [
          {
            provider: "anilist",
            state: "permission_required",
            configured: false,
            oauth: false,
            server_credentials: false,
            linked: false,
            last_success: null,
            error: "Approval required",
            expires_at: null,
          },
          {
            provider: "metron",
            state: "disconnected",
            configured: true,
            oauth: false,
            server_credentials: false,
            linked: false,
            last_success: null,
            error: null,
            expires_at: null,
          },
        ],
      })
    })

  const history = createMemoryHistory({
    initialEntries: ["/settings/integrations"],
  })

  const router = createRouter({ routeTree, history, isServer: false })

  try {
    await router.load()
    await act(async () => {
      root.render(createElement(RouterProvider, { router }))
    })
    const code = document.querySelector<HTMLInputElement>('input[name="code"]')

    if (code === null) throw new Error("Missing member verification form")
    expect(code.type).toBe("password")
    expect(document.body.textContent).not.toContain("Connect Metron")
    code.value = "fixture-code"
    await act(async () => {
      code.form?.requestSubmit()
    })
    expect(document.body.textContent).toContain("Connect Metron")
    expect(document.body.textContent).toContain("Approval required")
    expect(document.body.textContent).not.toContain("Sign in with AniList")
    expect(document.documentElement.outerHTML).not.toContain("fixture-code")

    const other = [...document.querySelectorAll("button")].find((button) =>
      button.textContent?.endsWith("Robin")
    )

    if (other === undefined) throw new Error("Missing member switcher")
    await act(async () => {
      other.click()
    })
    expect(verified).toBe(false)
    expect(document.body.textContent).toContain("Verify as Robin")
    expect(document.body.textContent).not.toContain("Connect Metron")
  } finally {
    requests.mockRestore()

    if (loader !== undefined) IntegrationsRoute.options.loader = loader
  }
})
