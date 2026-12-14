import { useEffect, useState } from "react"
import { useIdleBlock } from "@/components/idle-block"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogDescription,
  DialogFooter,
  DialogClose,
} from "@/components/ui/dialog"
import { canWake, type Host, type HostRead, type Command } from "@/lib/hosts"
import { pollWhileVisible } from "@/lib/poll-while-visible"

const labels = { wake: "Wake", reboot: "Reboot", shutdown: "Shut down" }

const names = { nika: "Nika", zaza: "Zaza", vivi: "Vivi", lili: "Lili" }

const states = { online: "Online", offline: "Offline", unknown: "Unknown" }

const problems = {
  conflict: "The host cannot accept this action right now. Check its status.",
  limited: "Too many requests. Wait a moment and check again.",
  unconfigured: "Not set up on this server.",
  unconfirmed:
    "Could not confirm the host’s status. Check again before retrying.",
  timeout: "Timed out waiting for confirmation. Check again.",
}

type View =
  | HostRead
  | { phase: "checking" }
  | { phase: "sending"; action: Command["action"] }
  | { phase: "confirm"; action: "reboot" | "shutdown" }

const lost = (): HostRead => ({ phase: "unavailable", reason: "unconfirmed" })

function message(view: View): string {
  switch (view.phase) {
    case "checking":
      return "Checking…"
    case "sending":
      return `Sending ${labels[view.action].toLowerCase()} request…`
    case "unavailable":
      return problems[view.reason]
    case "pending":
      return `${labels[view.action]} requested. Waiting for confirmation…`
    case "completed":
      return `${labels[view.action]} completed.`
    case "failed":
      return `${labels[view.action]} failed.`
    case "timed_out":
      return `${labels[view.action]} timed out.`
    case "idle":
    case "confirm":
      return ""
  }
}

export function HostControls({
  host,
  read,
  send,
}: {
  host: Host
  read: (host: Host) => Promise<HostRead>
  send: (command: Command) => Promise<HostRead>
}): React.JSX.Element {
  const [view, setView] = useState<View>({ phase: "checking" })
  const name = names[host]

  const busy =
    view.phase === "checking" ||
    view.phase === "sending" ||
    view.phase === "pending"

  const scheduled =
    host === "lili" && view.phase === "pending" && view.action === "shutdown"

  const rebootingServer =
    host === "lili" && view.phase === "pending" && view.action === "reboot"

  const operationId = view.phase === "pending" ? view.operation_id : undefined

  useIdleBlock(view.phase === "confirm" || view.phase === "sending")

  useEffect(() => {
    if (view.phase === "checking") {
      let active = true
      void read(host)
        .catch(lost)
        .then((next) => {
          if (active) setView(next)
        })

      return () => {
        active = false
      }
    }

    if (view.phase !== "pending" || scheduled) return

    const stop = pollWhileVisible(
      () => read(host).catch(lost),
      (next) => {
        if (rebootingServer && next?.phase === "unavailable") return

        if (next)
          setView(
            next.phase === "unavailable" || next.operation_id === operationId
              ? next
              : lost()
          )
      },
      () => 3000
    )

    const deadline = setTimeout(() => {
      stop()
      setView({ phase: "unavailable", reason: "timeout" })
    }, 150000)

    return () => {
      stop()
      clearTimeout(deadline)
    }
  }, [host, read, view.phase, operationId, scheduled, rebootingServer])

  async function dispatch(action: Command["action"]) {
    setView({ phase: "sending", action })
    setView(await send({ host, action }).catch(lost))
  }

  const status = !scheduled && "status" in view ? view.status : "unknown"

  const detail = scheduled
    ? "Shutdown scheduled. OpenHome cannot verify power-off."
    : message(view)

  return (
    <section
      aria-labelledby={`host-${host}`}
      className="grid min-w-0 content-start gap-3 border-t border-border pt-5"
    >
      <header className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h2
          id={`host-${host}`}
          className="text-lead leading-heading font-medium tracking-title"
        >
          {name}
        </h2>
        <span className="text-small text-muted-ink" role="status">
          {states[status]}
        </span>
        <Button
          className="ml-auto"
          variant="ghost"
          aria-label={`Check ${name} again`}
          disabled={busy && !scheduled}
          onClick={() => setView({ phase: "checking" })}
        >
          Check again
        </Button>
      </header>
      <div className="flex flex-wrap gap-2">
        {canWake(host) ? (
          <Button
            size="plate"
            variant="outline"
            aria-label={`Wake ${name}`}
            disabled={busy || status !== "offline"}
            onClick={() => void dispatch("wake")}
          >
            Wake
          </Button>
        ) : null}
        {(["reboot", "shutdown"] as const).map((action) => (
          <Button
            size="plate"
            key={action}
            variant="outline"
            aria-label={`${labels[action]} ${name}`}
            disabled={busy || status !== "online"}
            onClick={() => setView({ phase: "confirm", action })}
          >
            {labels[action]}
          </Button>
        ))}
      </div>
      {host === "nika" && status === "offline" ? (
        <p className="text-small text-muted-ink">
          After waking, Nika may need its disk passphrase at the keyboard.
        </p>
      ) : null}
      {detail ? (
        <p role="status" className="text-small text-muted-ink">
          {detail}
        </p>
      ) : null}
      <Dialog
        open={view.phase === "confirm"}
        onOpenChange={(open) => {
          if (!open && view.phase === "confirm") setView({ phase: "checking" })
        }}
      >
        {view.phase === "confirm" ? (
          <DialogContent showCloseButton={false}>
            <DialogTitle>
              {labels[view.action]} {name}?
            </DialogTitle>
            <DialogDescription>
              Anyone using {name} will be disconnected. Unsaved work may be
              lost.
              {host === "lili" && view.action === "shutdown"
                ? " OpenHome will be unavailable until someone physically turns Lili back on."
                : null}
              {host === "lili" && view.action === "reboot"
                ? " OpenHome will be unavailable while Lili reboots."
                : null}
              {host === "vivi"
                ? " Vaultwarden and DNS may be interrupted. Turning Vivi back on may require physical access."
                : null}
              {host === "nika"
                ? " Someone may need to enter the disk passphrase at Nika before it comes back online."
                : null}
            </DialogDescription>
            <DialogFooter>
              <DialogClose render={<Button variant="outline" />}>
                Cancel
              </DialogClose>
              <Button
                variant="destructive"
                onClick={() => void dispatch(view.action)}
              >
                {labels[view.action]} {name}
              </Button>
            </DialogFooter>
          </DialogContent>
        ) : null}
      </Dialog>
    </section>
  )
}
