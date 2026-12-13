import { useState } from "react"
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select"
import type { BodyWeight } from "@/lib/body-profile"
import { fixedDecimal } from "@/lib/number-format"

const readingTime = new Intl.DateTimeFormat("en-GB", {
  timeZone: "Europe/Copenhagen",
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
})

const measurement = new Intl.NumberFormat("en-GB", {
  maximumFractionDigits: 2,
})

export function BodyComposition({
  history,
}: {
  readonly history: ReadonlyArray<BodyWeight>
}): React.JSX.Element | null {
  const [selected, setSelected] = useState<number>()

  const readings = history
    .flatMap(({ id, weight_kg, composition }) =>
      composition ? [{ id, weight_kg, ...composition }] : []
    )
    .reverse()

  const reading = readings.find(({ id }) => id === selected) ?? readings[0]

  if (!reading) return null

  return (
    <section
      aria-labelledby="body-composition-title"
      className="grid gap-5 rounded-panel bg-tile p-5"
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 id="body-composition-title" className="text-value font-semibold">
            Body composition
          </h2>
          <p className="text-muted-ink tabular-nums">
            BF700 · {measurement.format(reading.weight_kg)} kg
          </p>
        </div>
        {readings.length === 1 ? (
          <time dateTime={reading.measured_at}>
            {readingTime.format(new Date(reading.measured_at))}
          </time>
        ) : (
          <>
            <label className="sr-only" htmlFor="body-scale-reading">
              Scale reading
            </label>
            <NativeSelect
              id="body-scale-reading"
              size="field"
              className="max-w-full"
              value={reading.id}
              onChange={(event) =>
                setSelected(Number(event.currentTarget.value))
              }
            >
              {readings.map(({ id, measured_at }) => (
                <NativeSelectOption key={id} value={id}>
                  {readingTime.format(new Date(measured_at))}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </>
        )}
      </div>
      <dl className="grid grid-cols-2 gap-x-3 gap-y-5 min-[500px]:grid-cols-3">
        <Metric
          label="Body fat"
          value={reading.body_fat_pct}
          unit="%"
          mass={reading.body_fat_kg}
        />
        <Metric
          label="Body water"
          value={reading.body_water_pct}
          unit="%"
          mass={reading.body_water_kg}
        />
        <Metric
          label="Muscle"
          value={reading.muscle_pct}
          unit="%"
          mass={reading.muscle_kg}
        />
        <Metric label="Bone mass" value={reading.bone_mass_kg} unit="kg" />
        <Metric label="BMI" value={reading.bmi} />
        <Metric label="Impedance" value={reading.impedance_ohm} unit="Ω" />
      </dl>
      <dl className="grid grid-cols-2 gap-3 border-t border-input pt-4">
        <Metric
          label="Basal metabolic rate (BMR)"
          value={reading.bmr_kcal_per_day}
          unit="kcal/day"
        />
        <Metric
          label="Active metabolic rate (AMR)"
          value={reading.amr_kcal_per_day}
          unit="kcal/day"
        />
      </dl>
    </section>
  )
}

function Metric({
  label,
  value,
  unit,
  mass,
}: {
  readonly label: string
  readonly value: number | null
  readonly unit?: string
  readonly mass?: number | null
}): React.JSX.Element {
  return (
    <div>
      <dt className="text-small font-medium text-muted-ink">{label}</dt>
      <dd className="tabular-nums">
        {value === null ? (
          <span className="text-small text-muted-ink">Unavailable</span>
        ) : (
          <>
            <strong className="text-value font-medium">
              {measurement.format(value)}
            </strong>
            {unit !== undefined ? (
              <span className="text-small"> {unit}</span>
            ) : null}
          </>
        )}
        {mass != null ? (
          <span className="block text-small text-muted-ink">
            Est. {fixedDecimal.format(mass)} kg
          </span>
        ) : null}
      </dd>
    </div>
  )
}
