import { z } from "zod"

export const hostName = z.enum(["nika", "zaza", "vivi", "lili"])

export const canWake = (host: Host) => host === "nika" || host === "zaza"

const action = z.enum(["wake", "reboot", "shutdown"])

export const hostCommand = z
  .object({ host: hostName, action })
  .refine(({ host, action }) => canWake(host) || action !== "wake")

const base = z.object({
  host: hostName,
  status: z.enum(["online", "offline", "unknown"]),
})

export const hostSnapshot = z.discriminatedUnion("phase", [
  base.extend({
    phase: z.literal("idle"),
    action: z.null(),
    operation_id: z.null(),
  }),
  base.extend({ phase: z.literal("pending"), action, operation_id: z.uuid() }),
  base.extend({
    phase: z.enum(["completed", "timed_out", "failed"]),
    action,
    operation_id: z.uuid(),
  }),
])

export type Host = z.infer<typeof hostName>

export type Command = z.infer<typeof hostCommand>

export type HostRead =
  | z.infer<typeof hostSnapshot>
  | {
      phase: "unavailable"
      reason:
        | "conflict"
        | "limited"
        | "unconfigured"
        | "unconfirmed"
        | "timeout"
    }
