import { z } from "zod"
import type { ConnectionFailure } from "./connection"

export const adguardStatus = z.object({
  protection_enabled: z.boolean(),
  protection_disabled_duration: z.number().int().nonnegative().catch(0),
  version: z.string().catch(""),
  running: z.boolean(),
})

export type AdguardFailure =
  | ConnectionFailure
  | "not-configured"
  | "adguard-credential"
  | "upstream-failed"
  | "unconfirmed"
  | "invalid"

export type Protection =
  | { state: "on" }
  | { state: "off" }
  | { state: "paused"; until: string }
  | { state: "stopped" }

export type AdguardSnapshot = {
  protection: Protection
  version: string
  checkedAt: string
}

export type AdguardRead =
  | { state: "available"; snapshot: AdguardSnapshot }
  | { state: "unavailable"; reason: AdguardFailure; checkedAt: string }

export const pauseChoices = [
  { minutes: 10, label: "10 min" },
  { minutes: 60, label: "1 hour" },
  { minutes: 480, label: "8 hours" },
] as const

export const adguardAction = z.discriminatedUnion("action", [
  z.object({ action: z.literal("enable") }),
  z.object({ action: z.literal("disable") }),
  z.object({
    action: z.literal("pause"),
    minutes: z.union(pauseChoices.map(({ minutes }) => z.literal(minutes))),
  }),
])

export type AdguardAction = z.infer<typeof adguardAction>

export function protectionOf(
  status: z.infer<typeof adguardStatus>,
  checkedAt: Date
): Protection {
  if (!status.running) return { state: "stopped" }

  if (status.protection_enabled) return { state: "on" }

  if (status.protection_disabled_duration > 0)
    return {
      state: "paused",
      until: new Date(
        checkedAt.getTime() + status.protection_disabled_duration
      ).toISOString(),
    }

  return { state: "off" }
}

export function adguardFailure(
  status: number,
  message?: string
): AdguardFailure {
  if (
    status === 503 &&
    message === "AdGuard rejected the configured credentials"
  )
    return "adguard-credential"

  if (status === 503 && message === "AdGuard is not configured")
    return "not-configured"

  if (status === 400 || status === 422) return "invalid"

  if (status === 500 || status === 502 || status === 504)
    return "upstream-failed"

  return "unavailable"
}

export const failureCopy: Record<
  AdguardFailure,
  { tag: string; detail: string }
> = {
  "missing-configuration": {
    tag: "Not set up",
    detail: "Connect OpenHome to see and change ad blocking.",
  },
  "invalid-configuration": {
    tag: "Check setup",
    detail:
      "The OpenHome connection needs a correction. Open Connection for setup help.",
  },
  "rejected-credential": {
    tag: "Key rejected",
    detail: "OpenHome rejected the API key. Open Connection for setup help.",
  },
  unreachable: {
    tag: "Offline",
    detail: "OpenHome is unreachable. Check the connection and try again.",
  },
  unavailable: {
    tag: "Not responding",
    detail: "OpenHome is not responding normally. Try again in a moment.",
  },
  "not-configured": {
    tag: "Not set up",
    detail:
      "AdGuard is not configured in OpenHome. Ask the installer to add the AdGuard address and login, then check again.",
  },
  "adguard-credential": {
    tag: "Login rejected",
    detail:
      "Check the AdGuard username and password configured on the OpenHome server, then try again.",
  },
  "upstream-failed": {
    tag: "AdGuard silent",
    detail:
      "OpenHome could not reach AdGuard. Check that the AdGuard server is running, then try again.",
  },
  unconfirmed: {
    tag: "Not confirmed",
    detail:
      "AdGuard reported a different protection state. Check again or retry.",
  },
  invalid: {
    tag: "Refused",
    detail: "AdGuard refused that change. Check the state and try again.",
  },
}

export function isSetupFailure(reason: AdguardFailure): boolean {
  return (
    reason === "missing-configuration" ||
    reason === "invalid-configuration" ||
    reason === "rejected-credential"
  )
}
