import { fraction } from "@/lib/fraction"
import { copenhagenClock } from "@/lib/calendar"
import { capsLabel, clockTimes } from "@/components/training-shared"
import { BedIcon } from "@phosphor-icons/react/dist/csr/Bed"
import { HourglassMediumIcon } from "@phosphor-icons/react/dist/csr/HourglassMedium"
import { MoonIcon } from "@phosphor-icons/react/dist/csr/Moon"
import { SunIcon } from "@phosphor-icons/react/dist/csr/Sun"
import { Hypnogram } from "@/components/hypnogram"
import {
  clockDuration,
  restBand,
  restReferenceMin,
  shortDuration,
  spokenDuration,
} from "@/lib/recovery-score"
import {
  type MetricTrend,
  type RecoveryDay,
  type TrainingRead,
} from "@/lib/training"

const stageOrder = ["deep", "rem", "light", "awake"] as const

const stageNames: Record<(typeof stageOrder)[number], string> = {
  deep: "Deep",
  rem: "REM",
  light: "Light",
  awake: "Awake",
}

export function Night({
  data,
  trend,
  missing,
}: {
  readonly data: RecoveryDay
  readonly trend: TrainingRead<MetricTrend>
  readonly missing: string
}): React.JSX.Element {
  const sessions = data.sleep.sessions

  const staged = sessions
    .filter((session) => session.stages !== null && session.stages.length > 0)
    .reduce<(typeof sessions)[number] | undefined>(
      (longest, session) =>
        longest === undefined || session.duration_min > longest.duration_min
          ? session
          : longest,
      undefined
    )

  const awake = sessions.reduce(
    (sum, session) => sum + (session.stage_min?.awake ?? 0),
    0
  )

  const stages = {
    deep: data.sleep.deep.value,
    rem: data.sleep.rem.value,
    light: data.sleep.light.value,
    awake: sessions.some((session) => session.stage_min !== null)
      ? awake
      : null,
  }

  const total = stageOrder.reduce((sum, stage) => sum + (stages[stage] ?? 0), 0)

  const efficiency = data.sleep.efficiency.value
  const disturbances = data.sleep.disturbances.value

  return (
    <section
      className="flex flex-col gap-5 rounded-panel bg-tile p-plate"
      aria-label="Sleep"
    >
      <div className="grid grid-cols-flanked items-center gap-night-head max-[700px]:grid-cols-lead">
        <MoonIcon
          className="text-stage-deep"
          size={22}
          weight="fill"
          aria-hidden="true"
        />
        {staged !== undefined ? null : sessions.length === 0 ? (
          <p
            data-gap="true"
            className="text-gap-hidden! before:text-gap-medium before:text-muted-ink before:content-(--gap-dash)"
          >
            <span className="sr-only">
              {data.noop.coverage.sleep_sessions === "covered"
                ? "No sleep sessions recorded for this night."
                : "Sleep sessions have unknown coverage; they may not have synced."}
            </span>
          </p>
        ) : (
          <SleepClock sessions={sessions} asleep={data.sleep.total.value} />
        )}
        <dl className="flex gap-night-stats max-[700px]:col-span-full">
          <div className="grid gap-0.5">
            <dt className={capsLabel}>Efficiency</dt>
            <dd
              data-gap={efficiency === null}
              className="text-stat font-semibold tracking-figure-tight tabular-nums data-[gap=true]:text-gap-hidden! data-[gap=true]:before:text-gap-medium data-[gap=true]:before:text-muted-ink data-[gap=true]:before:content-(--gap-dash)"
            >
              {efficiency === null
                ? missing
                : `${Math.round(efficiency * 100)}%`}
            </dd>
          </div>
          <div className="grid gap-0.5">
            <dt className={capsLabel}>Wake-ups</dt>
            <dd
              data-gap={disturbances === null}
              className="text-stat font-semibold tracking-figure-tight tabular-nums data-[gap=true]:text-gap-hidden! data-[gap=true]:before:text-gap-medium data-[gap=true]:before:text-muted-ink data-[gap=true]:before:content-(--gap-dash)"
            >
              {disturbances === null ? missing : disturbances}
            </dd>
          </div>
        </dl>
      </div>
      {staged !== undefined ? (
        <>
          <Hypnogram session={staged} asleep={data.sleep.total.value} />
          <SleepSessionList sessions={sessions} />
        </>
      ) : total === 0 ? null : (
        <>
          <div
            data-slot="today-stages"
            className="flex h-5 gap-0.75 overflow-hidden rounded-full"
            aria-hidden="true"
          >
            {stageOrder.map((stage) =>
              (stages[stage] ?? 0) > 0 ? (
                <span
                  key={stage}
                  data-stage={stage}
                  className="min-w-1 flex-(--minutes) bg-stage motion-safe:origin-left motion-safe:animate-stage-grow"
                  // SAFETY: CSSProperties omits custom properties; --minutes is the stage's share weight.
                  style={
                    { "--minutes": stages[stage] ?? 0 } as React.CSSProperties
                  }
                />
              ) : null
            )}
          </div>
          <dl className="flex flex-wrap gap-x-stage-legend gap-y-3">
            {stageOrder.map((stage) => {
              const minutes = stages[stage]

              return (
                <div key={stage} data-stage={stage} className="grid gap-0.5">
                  <dt
                    className={`inline-flex items-center gap-1.5 before:size-2 before:rounded-full before:bg-stage ${capsLabel}`}
                  >
                    {stageNames[stage]}
                  </dt>
                  <dd
                    data-gap={minutes === null}
                    className="text-xlarge font-semibold tabular-nums data-[gap=true]:text-gap-hidden! data-[gap=true]:before:text-gap-medium data-[gap=true]:before:text-muted-ink data-[gap=true]:before:content-(--gap-dash)"
                  >
                    {minutes === null ? missing : shortDuration(minutes)}
                  </dd>
                </div>
              )
            })}
          </dl>
        </>
      )}
      {trend.state === "available" ? (
        <NightHistory trend={trend.data} day={data.day} />
      ) : null}
    </section>
  )
}

function SleepSessionList({
  sessions,
}: {
  readonly sessions: RecoveryDay["sleep"]["sessions"]
}): React.JSX.Element {
  return (
    <ul className="sr-only">
      {sessions.map((session) => (
        <li key={`${session.source}/${session.start}`}>
          {copenhagenClock.format(new Date(session.start))} to{" "}
          {copenhagenClock.format(new Date(session.end))},{" "}
          {spokenDuration(session.duration_min)}
          {session.user_edited ? " · User edited" : ""}
          {session.staging_sparse === true ? " · Sparse staging" : ""}
        </li>
      ))}
    </ul>
  )
}

function SleepClock({
  sessions,
  asleep,
}: {
  readonly sessions: RecoveryDay["sleep"]["sessions"]
  readonly asleep: number | null
}): React.JSX.Element {
  const hour = 3_600_000
  const starts = sessions.map((session) => Date.parse(session.start))
  const ends = sessions.map((session) => Date.parse(session.end))
  const from = Math.floor(Math.min(...starts) / hour) * hour - hour
  const to = Math.ceil(Math.max(...ends) / hour) * hour + hour
  const span = to - from

  const main = sessions.reduce((longest, session) =>
    session.duration_min > longest.duration_min ? session : longest
  )

  return (
    <div className="grid gap-2">
      <p className={clockTimes}>
        <span>
          <BedIcon size={18} aria-hidden="true" />
          <span className="sr-only">Asleep </span>
          {copenhagenClock.format(new Date(main.start))}
        </span>
        {asleep === null ? null : (
          <span>
            <HourglassMediumIcon size={18} aria-hidden="true" />
            <span className="sr-only">Slept </span>
            {clockDuration(asleep)}
          </span>
        )}
        <span>
          <SunIcon size={18} aria-hidden="true" />
          <span className="sr-only">Awake </span>
          {copenhagenClock.format(new Date(main.end))}
        </span>
      </p>
      <div
        className="relative h-3.5 rounded-full bg-wash-strong"
        aria-hidden="true"
      >
        {sessions.map((session) => {
          const start = Date.parse(session.start)
          const end = Date.parse(session.end)

          return (
            <span
              key={`${session.source}/${session.start}`}
              className={`absolute inset-y-0 left-(--from) w-(--share) min-w-3.5 rounded-full ${session === main ? "bg-stage-deep" : "bg-stage-light"}`}
              style={{
                "--from": fraction((start - from) / span),
                "--share": fraction((end - start) / span),
              }}
            />
          )
        })}
      </div>
      <p
        className="flex justify-between text-caption text-muted-ink tabular-nums"
        aria-hidden="true"
      >
        <span>{copenhagenClock.format(new Date(from))}</span>
        <span>{copenhagenClock.format(new Date(to))}</span>
      </p>
      <SleepSessionList sessions={sessions} />
    </div>
  )
}

function NightHistory({
  trend,
  day,
}: {
  readonly trend: MetricTrend
  readonly day: string
}): React.JSX.Element {
  const top = Math.max(
    restReferenceMin * 1.25,
    ...trend.daily_points.map((point) => point.value ?? 0)
  )

  const recorded = trend.daily_points.flatMap((point) =>
    point.value === null ? [] : [point.value]
  )

  const average =
    recorded.length === 0
      ? null
      : recorded.reduce((sum, value) => sum + value, 0) / recorded.length

  return (
    <figure className="mt-2 grid grid-cols-trail items-end gap-4">
      <div
        data-slot="night-history-bars"
        className="relative flex h-18 items-end gap-0.75"
        aria-hidden="true"
      >
        {trend.daily_points.map((point) => (
          <span
            key={point.day}
            data-band={restBand(point.value)}
            className={`h-(--share) min-h-0.5 flex-1 rounded-xs bg-band ${point.day === day ? "" : "opacity-32"}`}
            title={`${point.day} · ${point.value === null ? "–" : clockDuration(point.value)}`}
            style={{ "--share": fraction((point.value ?? 0) / top) }}
          />
        ))}
      </div>
      <figcaption className="grid justify-items-end text-label text-muted-ink tabular-nums *:last:text-large *:last:font-semibold *:last:text-ink">
        <span aria-hidden="true">{trend.daily_points.length}d</span>
        {average === null ? null : (
          <span>
            <span className="sr-only">
              {trend.daily_points.length}-night average:{" "}
            </span>
            <span aria-hidden="true">⌀ </span>
            {clockDuration(average)}
          </span>
        )}
      </figcaption>
    </figure>
  )
}
