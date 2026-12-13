import { useEffect, useState } from "react"
import {
  unavailableDepartures,
  upcomingDepartures,
  type DeparturesRead,
} from "@/lib/departures"
import { pollWhileVisible } from "@/lib/poll-while-visible"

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

    function update(next: DeparturesRead = latest): void {
      const now = new Date()
      latest = keepUpcoming(latest, next, now)
      setSnapshot({ initial, departures: latest, now })
    }

    update()

    return pollWhileVisible(
      () => readDepartures().catch(() => unavailableDepartures),
      update,
      () => minuteMs - (Date.now() % minuteMs)
    )
  }, [initial, readDepartures])

  return children(snapshot.departures, snapshot.now)
}
