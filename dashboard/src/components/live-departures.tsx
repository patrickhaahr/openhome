import { useEffect, useState } from "react"
import {
  unavailableDepartures,
  upcomingDepartures,
  type DeparturesRead,
} from "@/lib/departures"

type Polling =
  | { state: "scheduled"; timer: ReturnType<typeof setTimeout> }
  | { state: "reading" }
  | { state: "hidden" }
  | { state: "disposed" }

const minuteMs = 60_000

export function keepUpcoming(
  previous: DeparturesRead,
  next: DeparturesRead,
  now: Date
): DeparturesRead {
  if (
    next.state === "unavailable" &&
    next.reason === "provider-unavailable" &&
    previous.state === "available" &&
    upcomingDepartures(previous.board, now).length > 0
  )
    return previous

  return next
}

export function LiveDepartures({
  initial,
  openedAt,
  readDepartures,
  children,
}: {
  initial: DeparturesRead
  openedAt: string
  readDepartures: () => Promise<DeparturesRead>
  children: (departures: DeparturesRead, now: Date) => React.ReactNode
}): React.ReactNode {
  const [snapshot, setSnapshot] = useState(() => ({
    initial,
    departures: initial,
    now: new Date(openedAt),
  }))

  if (snapshot.initial !== initial) {
    setSnapshot({ initial, departures: initial, now: snapshot.now })
  }

  useEffect(() => {
    let latest = initial
    let polling: Polling = { state: "hidden" }

    function enter(next: Polling): void {
      if (polling.state === "disposed") {
        if (next.state === "scheduled") clearTimeout(next.timer)

        return
      }

      if (polling.state === "scheduled") clearTimeout(polling.timer)
      polling = next
    }

    function isReading(): boolean {
      return polling.state === "reading"
    }

    function isDisposed(): boolean {
      return polling.state === "disposed"
    }

    function isHidden(): boolean {
      return document.visibilityState === "hidden"
    }

    function show(): void {
      setSnapshot({ initial, departures: latest, now: new Date() })
    }

    function park(): void {
      if (isHidden()) {
        enter({ state: "hidden" })

        return
      }

      enter({
        state: "scheduled",
        timer: setTimeout(
          () => {
            void refresh()
          },
          minuteMs - (Date.now() % minuteMs)
        ),
      })
    }

    async function refresh(): Promise<void> {
      if (isDisposed()) return

      show()

      if (isReading()) return
      enter({ state: "reading" })

      const result = await readDepartures().catch(() => unavailableDepartures)

      if (isDisposed()) return

      latest = keepUpcoming(latest, result, new Date())
      show()
      park()
    }

    function visibilityChanged(): void {
      if (isHidden()) {
        if (!isReading()) enter({ state: "hidden" })

        return
      }

      void refresh()
    }

    show()
    park()
    document.addEventListener("visibilitychange", visibilityChanged)

    return () => {
      enter({ state: "disposed" })
      document.removeEventListener("visibilitychange", visibilityChanged)
    }
  }, [initial, readDepartures])

  return children(snapshot.departures, snapshot.now)
}
