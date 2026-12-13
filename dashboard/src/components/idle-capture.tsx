import { captureMoment, type Capture } from "@/lib/photos"

export function IdleCapture({
  capture,
}: {
  capture: Capture | undefined
}): React.ReactNode {
  const moment = captureMoment(capture?.takenAt)
  const location = capture?.location

  if (moment === undefined && location === undefined) return null

  return (
    <p
      data-slot="idle-capture"
      className="absolute right-margin bottom-margin z-2 mb-safe-bottom grid max-w-idle-capture justify-items-end gap-0.5 rounded-lg bg-ground/50 px-4 py-2.5 text-right text-idle-date leading-idle-snug font-medium tracking-figure-tight text-ink motion-safe:animate-idle-capture portrait:top-margin portrait:bottom-auto portrait:mt-idle-safe-top portrait:mb-0"
    >
      {location === undefined ? null : (
        <span data-slot="idle-capture-place" className="text-pretty">
          {location}
        </span>
      )}
      {moment === undefined ? null : (
        <span
          data-slot="idle-capture-time"
          className="text-idle-note font-normal tracking-figure tabular-nums"
        >
          <time dateTime={capture?.takenAt}>
            {moment.date} · {moment.time}
          </time>
        </span>
      )}
    </p>
  )
}
