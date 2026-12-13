import { z } from "zod"
import type { ConnectionFailure } from "./connection"

export const lightCommand = z.enum(["on", "off"])

export type LightCommand = z.infer<typeof lightCommand>

export type LightFailure = ConnectionFailure | "missing-device"

export type LightCommandResult =
  | { state: "accepted" }
  | { state: "failed"; reason: LightFailure }
