// @vitest-environment happy-dom

import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { HostControls } from "@/components/host-controls"
import type { HostRead } from "@/lib/hosts"

const online = {
  host: "nika",
  status: "online",
  action: null,
  phase: "idle",
  operation_id: null,
} as const

const offline = { ...online, status: "offline" } as const

const rebooting = {
  ...online,
  action: "reboot",
  phase: "pending",
  operation_id: "50a27603-189a-4a2d-b6d2-59e81da08f77",
} as const

let root: Root

let container: HTMLDivElement

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] })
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

function button(label: string) {
  const match = [...document.querySelectorAll("button")].find(
    (b) => b.textContent === label
  )

  if (!match) throw new Error(`Missing ${label}`)

  return match
}

async function click(label: string) {
  await act(async () => {
    button(label).click()
  })
}

async function render(read: () => Promise<HostRead>, reply: HostRead) {
  const send = vi.fn(async () => reply)
  await act(async () => {
    root.render(<HostControls host="nika" read={read} send={send} />)
  })

  return send
}

test("cancel leaves the host alone, reboot waits for server confirmation and never resends", async () => {
  const read = vi
    .fn<() => Promise<HostRead>>()
    .mockResolvedValueOnce(online)
    .mockResolvedValue({ ...rebooting, phase: "completed" })

  const send = await render(read, rebooting)
  expect(button("Wake").disabled).toBe(true)
  await click("Shut down")
  expect(document.body.textContent).toContain("Shut down Nika?")
  await click("Cancel")
  expect(send).not.toHaveBeenCalled()
  await click("Reboot")
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain(
    "disk passphrase"
  )
  await click("Reboot Nika")
  expect(send).toHaveBeenCalledWith({ host: "nika", action: "reboot" })
  expect(button("Reboot").disabled).toBe(true)
  expect(container.textContent).toContain("Reboot requested")
  await act(async () => vi.advanceTimersByTimeAsync(5000))
  expect(container.textContent).toContain("Reboot completed")
  expect(send).toHaveBeenCalledTimes(1)
})

test("offline permits wake only and a lost reply requires a fresh check", async () => {
  const read = vi
    .fn<() => Promise<HostRead>>()
    .mockResolvedValueOnce(offline)
    .mockResolvedValue(online)

  const send = await render(read, {
    phase: "unavailable",
    reason: "unconfirmed",
  })

  expect(button("Shut down").disabled).toBe(true)
  await click("Wake")
  expect(send).toHaveBeenCalledWith({ host: "nika", action: "wake" })
  expect(container.textContent).toContain("Unknown")
  expect(button("Reboot").disabled).toBe(true)
  expect(button("Wake").disabled).toBe(true)
  await click("Check again")
  expect(button("Reboot").disabled).toBe(false)
})

test("a pending operation discovered on load stops polling after the deadline", async () => {
  const read = vi.fn(async () => rebooting)
  await render(read, online)
  await act(async () => vi.advanceTimersByTimeAsync(151000))
  expect(container.textContent).toContain("Timed out")
  const calls = read.mock.calls.length
  await act(async () => vi.advanceTimersByTimeAsync(20000))
  expect(read).toHaveBeenCalledTimes(calls)
  expect(button("Reboot").disabled).toBe(true)
})

test("unknown and unconfigured are never treated as offline", async () => {
  const read = vi
    .fn<() => Promise<HostRead>>()
    .mockResolvedValueOnce({ phase: "unavailable", reason: "unconfigured" })
    .mockResolvedValue({ ...online, status: "unknown" })

  await render(read, online)
  expect(container.textContent).toContain("Not set up")
  await click("Check again")
  expect(container.textContent).toContain("Unknown")

  for (const name of ["Wake", "Reboot", "Shut down"])
    expect(button(name).disabled).toBe(true)
})

test("completion of a different reboot cannot confirm the requested one", async () => {
  const read = vi
    .fn<() => Promise<HostRead>>()
    .mockResolvedValueOnce(online)
    .mockResolvedValue({
      ...rebooting,
      phase: "completed",
      operation_id: "92391483-798f-4d54-9cf5-ad502a839214",
    })

  await render(read, rebooting)
  await click("Reboot")
  await click("Reboot Nika")
  await act(async () => vi.advanceTimersByTimeAsync(5000))
  expect(container.textContent).not.toContain("Reboot completed")
  expect(container.textContent).toContain("Could not confirm")
  expect(button("Reboot").disabled).toBe(true)
})
