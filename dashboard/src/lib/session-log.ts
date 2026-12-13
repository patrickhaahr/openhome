import { copenhagenDay } from "./calendar"

type PairableWorkout = {
  readonly id: number
  readonly date: string
}

type PairableStrap = {
  readonly start: string
  readonly sport: string
  readonly duration_min: number | null
}

type Session<W, S> = { readonly day: string } & (
  | { readonly workout: W; readonly strap: undefined }
  | { readonly workout: W | undefined; readonly strap: S }
)

const movement =
  /\b(run|running|jog|jogging|walk|walking|hike|hiking|trek|cycle|cycling|bike|biking|ride|riding|swim|swimming|row|rowing|ski|skiing|skate|skating|commute)\b/i

export function canPair(sport: string): boolean {
  return !movement.test(sport)
}

function earlier(a: PairableStrap, b: PairableStrap): number {
  return Date.parse(a.start) - Date.parse(b.start)
}

function byLengthThenStart(a: PairableStrap, b: PairableStrap): number {
  return (b.duration_min ?? 0) - (a.duration_min ?? 0) || earlier(a, b)
}

export function pairSessions<
  W extends PairableWorkout,
  S extends PairableStrap,
>(workouts: ReadonlyArray<W>, straps: ReadonlyArray<S>): Array<Session<W, S>> {
  type Day = { logged: W[]; recorded: S[] }

  const days = new Map<string, Day>()

  function onDay(day: string): Day {
    const group = days.get(day) ?? { logged: [], recorded: [] }

    days.set(day, group)

    return group
  }

  for (const workout of workouts) onDay(workout.date).logged.push(workout)

  for (const strap of straps)
    onDay(copenhagenDay(new Date(strap.start))).recorded.push(strap)

  const sessions: Array<Session<W, S>> = []

  for (const [day, { logged, recorded }] of days) {
    logged.sort((a, b) => a.id - b.id)

    const candidates = recorded
      .filter((strap) => canPair(strap.sport))
      .sort(byLengthThenStart)
      .slice(0, logged.length)
      .sort(earlier)

    const paired = new Map(candidates.map((strap, i) => [strap, logged[i]]))
    const matched = new Set(paired.values())

    for (const strap of recorded)
      sessions.push({ day, workout: paired.get(strap), strap })

    for (const workout of logged)
      if (!matched.has(workout))
        sessions.push({ day, workout, strap: undefined })
  }

  const clock = (session: Session<W, S>) =>
    session.strap === undefined ? 0 : Date.parse(session.strap.start)

  return sessions.sort(
    (a, b) =>
      b.day.localeCompare(a.day) ||
      clock(b) - clock(a) ||
      (b.workout?.id ?? 0) - (a.workout?.id ?? 0)
  )
}
