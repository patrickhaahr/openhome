import { cn } from "@/lib/utils"
import { timeFormat } from "./live-clock"

export function clockTime(instant: string): string {
  return timeFormat.format(new Date(instant))
}

export function minutesLabel(minutes: number): string {
  return minutes === 0 ? "Now" : `${minutes} min`
}

export function spokenMinutes(minutes: number): string {
  if (minutes === 0) return "leaving now"

  return minutes === 1 ? "in 1 minute" : `in ${minutes} minutes`
}

export function delayLabel(minutes: number): string | undefined {
  if (minutes === 0) return undefined

  return minutes > 0 ? `+${minutes} min` : `−${-minutes} min`
}

export function spokenDelay(minutes: number, plannedAt: string): string {
  if (minutes === 0) return "on time"

  const amount = Math.abs(minutes)
  const unit = amount === 1 ? "minute" : "minutes"

  return `${amount} ${unit} ${minutes > 0 ? "late" : "early"}, planned ${clockTime(plannedAt)}`
}

export function LinePill({
  line,
  className,
}: {
  line: string
  className?: string
}): React.JSX.Element {
  return (
    <span
      data-slot="departure-line"
      className={cn(
        "inline-flex min-w-travel-line items-center justify-center rounded-full bg-ink px-2.5 font-semibold text-ground tabular-nums",
        className
      )}
    >
      <span className="sr-only">Line </span>
      {line}
    </span>
  )
}
