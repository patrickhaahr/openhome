import { Suspense, useEffect } from "react"
import { Await } from "@tanstack/react-router"
import { BusIcon } from "@phosphor-icons/react/dist/csr/Bus"
import {
  clockTime,
  delayLabel,
  LinePill,
  minutesLabel,
  spokenDelay,
  spokenMinutes,
} from "./departure-parts"
import { LiveDepartures } from "./live-departures"
import { cn } from "@/lib/utils"
import {
  delayMinutes,
  minutesUntil,
  upcomingDepartures,
  type Departure,
  type DepartureBoard as Board,
  type DeparturesRead,
} from "@/lib/departures"
import { getDepartures } from "@/lib/departures.functions"

const headingId = "departures-heading"

const boardId = "departures"

function LandOnHash(): null {
  useEffect(() => {
    if (window.location.hash === `#${boardId}`)
      document.getElementById(boardId)?.scrollIntoView({ block: "start" })
  }, [])

  return null
}

export function DepartureBoard({
  departures,
  openedAt,
  inset,
}: {
  departures: Promise<DeparturesRead>
  openedAt: string
  inset: boolean
}): React.JSX.Element {
  return (
    <section
      id={boardId}
      data-slot="departure-board"
      aria-labelledby={headingId}
      className={cn(
        "grid max-w-360 scroll-mt-bar gap-6 pt-page-block",
        inset && "mx-auto px-margin pb-16 max-phone:pb-tabbar-room"
      )}
    >
      <Suspense
        fallback={
          <>
            <Heading>Departures</Heading>
            <p role="status" className="text-body-lg text-muted-ink">
              Checking departures…
            </p>
          </>
        }
      >
        <Await promise={departures}>
          {(initial) => (
            <>
              <LandOnHash />
              <LiveDepartures
                initial={initial}
                openedAt={openedAt}
                readDepartures={getDepartures}
              >
                {(read, now) =>
                  read.state === "available" ? (
                    <Rows board={read.board} now={now} />
                  ) : (
                    <>
                      <Heading>Departures</Heading>
                      <Note>
                        {read.reason === "missing-configuration"
                          ? "Departures need a stop. Set the Movia stop on OpenHome."
                          : "Departures are unavailable right now. They return on the next check."}
                      </Note>
                    </>
                  )
                }
              </LiveDepartures>
            </>
          )}
        </Await>
      </Suspense>
    </section>
  )
}

function Heading({
  children,
  asOf,
}: {
  children: React.ReactNode
  asOf?: string
}): React.JSX.Element {
  return (
    <header className="flex flex-wrap items-end justify-between gap-x-6 gap-y-2">
      <div className="grid gap-1">
        <p
          className="text-label font-medium tracking-caption text-muted-ink uppercase"
          aria-hidden="true"
        >
          Next buses
        </p>
        <h2
          id={headingId}
          className="text-title leading-heading font-medium tracking-title"
        >
          {children}
        </h2>
      </div>
      {asOf === undefined ? null : (
        <p className="text-small text-muted-ink tabular-nums">
          As of <time dateTime={asOf}>{clockTime(asOf)}</time>
        </p>
      )}
    </header>
  )
}

function Note({ children }: { children: React.ReactNode }): React.JSX.Element {
  return (
    <p
      role="status"
      className="flex items-center gap-3 text-body-lg text-muted-ink"
    >
      <BusIcon size={24} className="shrink-0" aria-hidden="true" />
      {children}
    </p>
  )
}

function Rows({ board, now }: { board: Board; now: Date }): React.JSX.Element {
  const rows = upcomingDepartures(board, now)
  const name = board.stop.name ?? "Departures"

  return (
    <>
      <Heading asOf={board.fetched_at}>
        {board.stop.name === null ? null : (
          <span className="sr-only">Departures from </span>
        )}
        {name}
      </Heading>
      {rows.length === 0 ? (
        <Note>No buses due right now.</Note>
      ) : (
        <ol className="grid divide-y divide-line border-y border-line">
          {rows.map((departure) => (
            <Row
              key={`${departure.line}-${departure.planned_at}-${departure.destination}`}
              departure={departure}
              now={now}
            />
          ))}
        </ol>
      )}
    </>
  )
}

function Row({
  departure,
  now,
}: {
  departure: Departure
  now: Date
}): React.JSX.Element {
  const minutes = minutesUntil(departure, now)
  const delay = delayMinutes(departure)
  const late = delayLabel(delay)

  return (
    <li
      data-slot="departure"
      className="grid grid-cols-travel-departure items-center gap-x-5 py-4 max-phone:gap-x-3"
    >
      <LinePill line={departure.line} className="h-9 text-body-lg" />
      <span className="min-w-0 truncate text-lead font-medium">
        <span className="sr-only">to </span>
        {departure.destination}
      </span>
      <span className="flex items-baseline gap-2 justify-self-end max-phone:flex-col-reverse max-phone:items-end max-phone:gap-0">
        {late === undefined ? null : (
          <span
            className={cn(
              "text-small font-medium tabular-nums",
              delay > 0 ? "text-danger" : "text-muted-ink"
            )}
            aria-hidden="true"
          >
            {late}
          </span>
        )}
        <time
          dateTime={departure.expected_at}
          className="text-lead font-medium tabular-nums"
        >
          <span className="sr-only">at </span>
          {clockTime(departure.expected_at)}
        </time>
        <span className="sr-only">
          , {spokenDelay(delay, departure.planned_at)}
        </span>
      </span>
      <span className="text-right text-body-lg text-muted-ink tabular-nums">
        <span aria-hidden="true">{minutesLabel(minutes)}</span>
        <span className="sr-only">, {spokenMinutes(minutes)}</span>
      </span>
    </li>
  )
}
