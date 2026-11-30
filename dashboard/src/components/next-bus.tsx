import { Suspense } from "react"
import { Await, Link } from "@tanstack/react-router"
import { BusIcon } from "@phosphor-icons/react/dist/csr/Bus"
import {
  clockTime,
  LinePill,
  minutesLabel,
  spokenMinutes,
} from "./departure-parts"
import { LiveDepartures } from "./live-departures"
import {
  minutesUntil,
  upcomingDepartures,
  type DeparturesRead,
} from "@/lib/departures"
import { getDepartures } from "@/lib/departures.functions"

export function NextBus({
  departures,
  openedAt,
}: {
  departures: Promise<DeparturesRead>
  openedAt: string
}): React.JSX.Element {
  return (
    <Suspense fallback={null}>
      <Await promise={departures}>
        {(initial) => (
          <LiveDepartures
            initial={initial}
            openedAt={openedAt}
            readDepartures={getDepartures}
          >
            {(read, now) => {
              if (read.state !== "available") return null

              const next = upcomingDepartures(read.board, now)[0]

              if (next === undefined) return null

              const minutes = minutesUntil(next, now)

              return (
                <Link
                  to="/travel"
                  hash="departures"
                  data-slot="next-bus"
                  className="group/bus flex max-w-full min-w-0 items-center gap-3 justify-self-end rounded-full py-1 text-inherit no-underline transition-lift duration-mid ease-app hover:-translate-y-0.5 active:scale-99 max-phone:justify-self-stretch"
                >
                  <h2 className="sr-only">Next bus</h2>
                  <BusIcon
                    size={22}
                    className="shrink-0 text-muted-ink"
                    aria-hidden="true"
                  />
                  <LinePill
                    line={next.line}
                    className="h-7 shrink-0 text-control"
                  />
                  <span className="min-w-0 truncate text-body-lg font-medium">
                    <span className="sr-only">to </span>
                    {next.destination}
                  </span>
                  <time
                    dateTime={next.expected_at}
                    className="shrink-0 text-body-lg text-muted-ink tabular-nums max-phone:ml-auto"
                  >
                    <span className="sr-only">at </span>
                    {clockTime(next.expected_at)}
                  </time>
                  <span className="shrink-0 text-lead font-medium tracking-figure-tight tabular-nums">
                    <span aria-hidden="true">{minutesLabel(minutes)}</span>
                    <span className="sr-only">, {spokenMinutes(minutes)}</span>
                  </span>
                </Link>
              )
            }}
          </LiveDepartures>
        )}
      </Await>
    </Suspense>
  )
}
