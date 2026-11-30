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

type Placement = "beside-map" | "page"

export function DepartureBoard({
  departures,
  openedAt,
  placement,
}: {
  departures: Promise<DeparturesRead>
  openedAt: string
  placement: Placement
}): React.JSX.Element {
  const beside = placement === "beside-map"

  return (
    <section
      id={boardId}
      data-slot="departure-board"
      data-placement={placement}
      aria-labelledby={headingId}
      className={cn(
        "grid max-w-360 scroll-mt-bar gap-6 pt-page-block",
        beside &&
          "mx-auto px-margin pb-16 max-phone:pb-tabbar-room tablet:absolute tablet:top-travel-inset tablet:right-travel-inset tablet:z-3 tablet:mx-0 tablet:max-h-travel-board-room tablet:w-travel-board tablet:content-start tablet:gap-4 tablet:overflow-y-auto tablet:overscroll-contain tablet:rounded-panel tablet:bg-ground tablet:p-5"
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
                    <Rows board={read.board} now={now} beside={beside} />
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

function Rows({
  board,
  now,
  beside,
}: {
  board: Board
  now: Date
  beside: boolean
}): React.JSX.Element {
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
        <ol
          className={cn(
            "grid divide-y divide-line border-y border-line",
            beside && "tablet:border-b-0"
          )}
        >
          {rows.map((departure) => (
            <Row
              key={`${departure.line}-${departure.planned_at}-${departure.destination}`}
              departure={departure}
              now={now}
              beside={beside}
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
  beside,
}: {
  departure: Departure
  now: Date
  beside: boolean
}): React.JSX.Element {
  const minutes = minutesUntil(departure, now)
  const delay = delayMinutes(departure)
  const late = delayLabel(delay)

  return (
    <li
      data-slot="departure"
      className={cn(
        "grid grid-cols-travel-departure items-center gap-x-5 py-4 max-phone:gap-x-3",
        beside &&
          "tablet:grid-cols-travel-departure-beside tablet:gap-x-3 tablet:gap-y-0.5 tablet:py-3"
      )}
    >
      <LinePill
        line={departure.line}
        className={cn("h-9 text-body-lg", beside && "tablet:row-span-2")}
      />
      <span
        className={cn(
          "min-w-0 truncate text-lead font-medium",
          beside && "tablet:row-span-2"
        )}
      >
        <span className="sr-only">to </span>
        {departure.destination}
      </span>
      <span
        className={cn(
          "flex items-baseline gap-2 justify-self-end max-phone:flex-col-reverse max-phone:items-end max-phone:gap-0",
          beside && "tablet:contents"
        )}
      >
        {late === undefined ? null : (
          <span
            className={cn(
              "text-small font-medium tabular-nums",
              delay > 0 ? "text-danger" : "text-muted-ink",
              beside &&
                "tablet:col-start-3 tablet:row-start-2 tablet:justify-self-end tablet:leading-none"
            )}
            aria-hidden="true"
          >
            {late}
          </span>
        )}
        <time
          dateTime={departure.expected_at}
          className={cn(
            "text-lead font-medium tabular-nums",
            beside &&
              "tablet:col-span-2 tablet:col-start-3 tablet:row-start-1 tablet:justify-self-end"
          )}
        >
          <span className="sr-only">at </span>
          {clockTime(departure.expected_at)}
        </time>
        <span className="sr-only">
          , {spokenDelay(delay, departure.planned_at)}
        </span>
      </span>
      <span
        className={cn(
          "text-right text-body-lg text-muted-ink tabular-nums",
          beside &&
            "tablet:col-start-4 tablet:row-start-2 tablet:text-small tablet:leading-none"
        )}
      >
        <span aria-hidden="true">{minutesLabel(minutes)}</span>
        <span className="sr-only">, {spokenMinutes(minutes)}</span>
      </span>
    </li>
  )
}
