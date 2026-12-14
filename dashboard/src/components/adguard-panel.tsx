import { useCallback, useEffect, useRef, useState } from "react"
import { ArrowClockwiseIcon } from "@phosphor-icons/react/dist/csr/ArrowClockwise"
import { WarningCircleIcon } from "@phosphor-icons/react/dist/csr/WarningCircle"
import { OpenConnectionLink } from "@/components/control-alert"
import { Button } from "@/components/ui/button"
import {
  failureCopy,
  isSetupFailure,
  pauseChoices,
  type AdguardAction,
  type AdguardFailure,
  type AdguardRead,
  type AdguardSnapshot,
  type Protection,
} from "@/lib/adguard"
import { copenhagenClock } from "@/lib/calendar"
import { pollWhileVisible } from "@/lib/poll-while-visible"

const POLL_MS = 20_000

const EXPIRY_GRACE_MS = 1500

type Model = {
  initial: AdguardRead
  last: AdguardSnapshot | undefined
  latest: AdguardRead
  checking: boolean
  pending: AdguardAction | undefined
  outcome:
    | { state: "done"; message: string }
    | { state: "failed"; reason: AdguardFailure; action: AdguardAction }
    | undefined
}

const lost = (): AdguardRead => ({
  state: "unavailable",
  reason: "unreachable",
  checkedAt: new Date().toISOString(),
})

function settled(previous: Model, result: AdguardRead): Model {
  return {
    ...previous,
    latest: result,
    outcome:
      previous.outcome?.state === "failed" ? previous.outcome : undefined,
    last: result.state === "available" ? result.snapshot : previous.last,
    checking: false,
  }
}

const clock = (iso: string): string => copenhagenClock.format(new Date(iso))

function actionName(action: AdguardAction): string {
  if (action.action === "enable") return "turn protection on"

  if (action.action === "disable") return "turn protection off"

  return `pause for ${pauseChoices.find(({ minutes }) => minutes === action.minutes)?.label ?? `${action.minutes} min`}`
}

function doneMessage(protection: Protection): string {
  switch (protection.state) {
    case "on":
      return "AdGuard confirms protection is on."
    case "off":
      return "AdGuard confirms protection is off."
    case "paused":
      return `AdGuard confirms protection is paused until ${clock(protection.until)}.`
    case "stopped":
      return "AdGuard reports that filtering is not running."
  }
}

const headline: Record<Protection["state"], string> = {
  on: "On",
  off: "Off",
  paused: "Paused",
  stopped: "Stopped",
}

function describe(protection: Protection, expired: boolean): string {
  switch (protection.state) {
    case "on":
      return "Ads and trackers are blocked for every device on the home network."
    case "off":
      return "Ads and trackers are not blocked until protection is turned back on."
    case "paused":
      return expired
        ? `The pause was due to end at ${clock(protection.until)}. Waiting for AdGuard to confirm protection is back on.`
        : `AdGuard turns protection back on at ${clock(protection.until)}.`
    case "stopped":
      return "AdGuard reports that DNS filtering is not running. Check the AdGuard server."
  }
}

function sameAction(a: AdguardAction | undefined, b: AdguardAction): boolean {
  if (a === undefined || a.action !== b.action) return false

  return (
    a.action !== "pause" || (b.action === "pause" && a.minutes === b.minutes)
  )
}

export function AdguardPanel({
  initial,
  read,
  change,
}: {
  initial: AdguardRead
  read: () => Promise<AdguardRead>
  change: (action: AdguardAction) => Promise<AdguardRead>
}): React.JSX.Element {
  const [model, setModel] = useState<Model>(() => ({
    initial,
    last: initial.state === "available" ? initial.snapshot : undefined,
    latest: initial,
    checking: false,
    pending: undefined,
    outcome: undefined,
  }))

  if (model.initial !== initial) {
    const next = { ...model, initial }
    setModel(model.pending === undefined ? settled(next, initial) : next)
  }

  const [expiredAt, setExpiredAt] = useState<string>()

  const operation = useRef<Promise<AdguardRead> | "changing" | undefined>(
    undefined
  )

  const check = useCallback(async () => {
    if (operation.current === "changing") return
    const request = read().catch(lost)
    operation.current = request
    setModel((previous) => ({ ...previous, checking: true }))
    const result = await request

    if (operation.current !== request) return
    operation.current = undefined
    setModel((previous) =>
      previous.checking ? settled(previous, result) : previous
    )
  }, [read])

  async function send(action: AdguardAction): Promise<void> {
    if (operation.current === "changing") return

    operation.current = "changing"
    setModel((previous) => ({
      ...previous,
      pending: action,
      checking: false,
      outcome: undefined,
    }))

    const result = await change(action).catch(lost)
    operation.current = undefined

    if (result.state === "available") {
      const expected = { enable: "on", disable: "off", pause: "paused" }[
        action.action
      ]

      const protection = result.snapshot.protection
      setModel((previous) => ({
        ...settled(previous, result),
        pending: undefined,
        outcome:
          protection.state === expected
            ? { state: "done", message: doneMessage(protection) }
            : { state: "failed", reason: "unconfirmed", action },
      }))
    } else {
      setModel((previous) => ({
        ...previous,
        pending: undefined,
        outcome: { state: "failed", reason: result.reason, action },
      }))
      await check()
    }
  }

  useEffect(
    () =>
      pollWhileVisible(
        check,
        () => undefined,
        () => POLL_MS
      ),
    [check]
  )

  const protection = model.last?.protection
  const until = protection?.state === "paused" ? protection.until : undefined
  const expired = until !== undefined && expiredAt === until

  useEffect(() => {
    if (until === undefined) return

    const wait = Math.max(0, new Date(until).getTime() - Date.now())

    const timer = setTimeout(() => {
      setExpiredAt(until)
      void check()
    }, wait + EXPIRY_GRACE_MS)

    return () => clearTimeout(timer)
  }, [until, check])

  const { latest, last, pending, outcome, checking } = model
  const failure = latest.state === "unavailable" ? latest.reason : undefined
  const stale = failure !== undefined && last !== undefined
  const canAct = latest.state === "available" && pending === undefined

  const announcement =
    pending !== undefined
      ? `Asking AdGuard to ${actionName(pending)}…`
      : outcome?.state === "done"
        ? outcome.message
        : outcome?.state === "failed"
          ? `Could not ${actionName(outcome.action)}. ${failureCopy[outcome.reason].detail}`
          : ""

  return (
    <section
      data-slot="adguard"
      aria-labelledby="adguard-heading"
      aria-busy={pending !== undefined || checking}
      className="grid min-w-0 content-start gap-page-block-snug"
    >
      <header className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
        <h2
          id="adguard-heading"
          className="text-lead leading-heading font-medium tracking-title"
        >
          Ad blocking
        </h2>
        <Freshness
          last={last}
          latest={latest}
          checking={checking}
          changing={pending !== undefined}
          check={() => void check()}
        />
      </header>

      {protection === undefined ? (
        <Unavailable
          reason={failure ?? "unavailable"}
          check={() => void check()}
          checking={checking}
        />
      ) : (
        <>
          <Status
            protection={protection}
            expired={expired}
            stale={stale}
            version={last?.version}
          />
          {failure === undefined || last === undefined ? null : (
            <Notice
              reason={failure}
              lead={`Last confirmed at ${clock(last.checkedAt)}.`}
            />
          )}
          <Actions
            protection={protection}
            pending={pending}
            failed={outcome?.state === "failed" ? outcome.action : undefined}
            disabled={!canAct}
            send={(action) => void send(action)}
          />
          {outcome?.state === "failed" ? (
            <Notice
              reason={outcome.reason}
              lead={`Could not ${actionName(outcome.action)}.`}
              role="alert"
            />
          ) : null}
        </>
      )}

      <p
        className="sr-only"
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {announcement}
      </p>
    </section>
  )
}

function Freshness({
  last,
  latest,
  checking,
  changing,
  check,
}: {
  last: AdguardSnapshot | undefined
  latest: AdguardRead
  checking: boolean
  changing: boolean
  check: () => void
}): React.JSX.Element {
  const label = checking
    ? "Checking AdGuard…"
    : last === undefined
      ? "Not confirmed yet"
      : latest.state === "available"
        ? `Checked ${clock(last.checkedAt)}`
        : `Last confirmed ${clock(last.checkedAt)}`

  return (
    <div className="flex items-center gap-2 text-small text-muted-ink">
      <span
        data-slot="adguard-freshness"
        className="tracking-figure tabular-nums"
      >
        {label}
      </span>
      <Button
        size="icon"
        variant="ghost"
        disabled={checking || changing}
        data-spinning={checking}
        title="Check AdGuard now"
        onClick={check}
      >
        <ArrowClockwiseIcon aria-hidden="true" />
        <span className="sr-only">Check AdGuard now</span>
      </Button>
    </div>
  )
}

function Status({
  protection,
  expired,
  stale,
  version,
}: {
  protection: Protection
  expired: boolean
  stale: boolean
  version: string | undefined
}): React.JSX.Element {
  return (
    <div
      data-slot="adguard-status"
      data-protection={protection.state}
      data-stale={stale}
      className="grid gap-4 data-[stale=true]:opacity-60"
    >
      <p className="flex flex-wrap items-center gap-server-dot-gap text-display leading-page-title font-medium tracking-page-title">
        <span
          aria-hidden="true"
          data-protection={protection.state}
          className="inline-block size-server-dot shrink-0 rounded-full border-4 border-muted-ink data-[protection=on]:border-sun data-[protection=on]:bg-sun data-[protection=paused]:border-sun data-[protection=stopped]:border-danger"
        />
        <span className="sr-only">Protection </span>
        {headline[protection.state]}
        {protection.state === "paused" ? (
          <span className="tracking-figure text-muted-ink tabular-nums">
            <span className="sr-only">until </span>
            <span aria-hidden="true">→ </span>
            {clock(protection.until)}
          </span>
        ) : null}
      </p>
      <p className="max-w-xl text-body-lg leading-prose text-pretty text-muted-ink">
        {describe(protection, expired)}
        {version === undefined || version === "" ? null : (
          <span className="block text-small">AdGuard Home {version}</span>
        )}
      </p>
    </div>
  )
}

function Actions({
  protection,
  pending,
  failed,
  disabled,
  send,
}: {
  protection: Protection
  pending: AdguardAction | undefined
  failed: AdguardAction | undefined
  disabled: boolean
  send: (action: AdguardAction) => void
}): React.JSX.Element {
  const on = protection.state === "on"

  function outcomeOf(action: AdguardAction): "pending" | "failed" | undefined {
    if (sameAction(pending, action)) return "pending"

    return sameAction(failed, action) ? "failed" : undefined
  }

  const primary: AdguardAction = on
    ? { action: "disable" }
    : { action: "enable" }

  return (
    <div className="flex flex-wrap items-center gap-x-6 gap-y-4">
      <Button
        size="plate-lg"
        variant={on ? "outline" : "default"}
        disabled={disabled}
        data-outcome={outcomeOf(primary)}
        onClick={() => send(primary)}
      >
        {on
          ? "Turn off"
          : protection.state === "paused"
            ? "Resume now"
            : "Turn on"}
      </Button>
      <div
        role="group"
        aria-labelledby="adguard-pause-label"
        className="flex flex-wrap items-center gap-2"
      >
        <span
          id="adguard-pause-label"
          className="mr-1 text-small font-medium text-muted-ink"
        >
          {protection.state === "paused" ? "Pause instead for" : "Pause for"}
        </span>
        {pauseChoices.map(({ minutes, label }) => {
          const action: AdguardAction = { action: "pause", minutes }

          return (
            <Button
              key={minutes}
              size="plate"
              variant="outline"
              disabled={disabled}
              data-outcome={outcomeOf(action)}
              onClick={() => send(action)}
            >
              {label}
            </Button>
          )
        })}
      </div>
    </div>
  )
}

function Notice({
  reason,
  lead,
  role,
}: {
  reason: AdguardFailure
  lead: string
  role?: "alert"
}): React.JSX.Element {
  const { tag, detail } = failureCopy[reason]

  return (
    <div
      data-slot="adguard-notice"
      role={role}
      className="flex max-w-xl flex-wrap items-start gap-x-3 gap-y-2 rounded-plate bg-wash px-4 py-3"
    >
      <span className="inline-flex items-center gap-1.5 text-small font-semibold tracking-nav text-danger">
        <WarningCircleIcon size={18} weight="fill" aria-hidden="true" />
        {tag}
      </span>
      <p className="min-w-0 flex-1 basis-64 text-small leading-prose text-pretty">
        {lead} {detail}
      </p>
      {isSetupFailure(reason) ? <OpenConnectionLink /> : null}
    </div>
  )
}

function Unavailable({
  reason,
  checking,
  check,
}: {
  reason: AdguardFailure
  checking: boolean
  check: () => void
}): React.JSX.Element {
  const { tag, detail } = failureCopy[reason]

  return (
    <div
      data-slot="adguard-unavailable"
      className="grid justify-items-start gap-5"
    >
      <p className="flex items-center gap-server-dot-gap text-display leading-page-title font-medium tracking-page-title">
        <span
          aria-hidden="true"
          className="inline-block size-server-dot shrink-0 rounded-full border-4 border-dashed border-muted-ink"
        />
        Unknown
      </p>
      <p className="max-w-xl text-body-lg leading-prose text-pretty">
        <span className="font-semibold text-danger">{tag}. </span>
        <span className="text-muted-ink">
          {detail} The dashboard does not guess whether ads are being blocked.
        </span>
      </p>
      <div className="flex flex-wrap gap-3">
        <Button size="plate-lg" disabled={checking} onClick={check}>
          {checking ? "Checking…" : "Check again"}
        </Button>
        {isSetupFailure(reason) || reason === "not-configured" ? (
          <OpenConnectionLink />
        ) : null}
      </div>
    </div>
  )
}
