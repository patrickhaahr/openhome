import { CheckCircleIcon } from "@phosphor-icons/react/dist/csr/CheckCircle"
import { CircleIcon } from "@phosphor-icons/react/dist/csr/Circle"
import { PencilSimpleIcon } from "@phosphor-icons/react/dist/csr/PencilSimple"
import { ReadingCover } from "@/components/reading-details"
import { Button } from "@/components/ui/button"
import {
  count,
  formats,
  nameOf,
  statuses,
  syncProvider,
  type Entry,
} from "@/lib/reading"

export function ReadingTile({
  item,
  number,
  busy,
  edit,
  detail,
  markRead,
}: {
  item: Entry
  number: number | undefined
  busy: boolean
  edit: () => void
  detail: () => void
  markRead: (item: Entry) => void
}): React.JSX.Element {
  const title = nameOf(item)
  const complete = item.status === "complete"

  const quick = !complete && syncProvider(item) === undefined

  return (
    <li className="grid min-w-0 gap-1">
      <button
        type="button"
        className="group/title grid min-w-0 gap-2 rounded-poster text-start"
        onClick={detail}
        aria-label={`View details for ${title}`}
      >
        <span className="relative">
          <ReadingCover title={title} url={item.metadata?.cover_url} />
          {number === undefined ? null : (
            <span className="absolute top-2 left-2 rounded-full bg-ground px-2 py-1 text-label font-semibold tabular-nums">
              {String(number).padStart(2, "0")}
            </span>
          )}
        </span>
        <span className="text-control leading-compact font-medium tracking-title wrap-anywhere">
          {title}
        </span>
      </button>
      <div className="flex items-center justify-between gap-1">
        <p className="grid text-small text-muted-ink tabular-nums">
          <span>{statuses[item.status]}</span>
          <span>
            {item.unit === "issue" || item.status === "planning"
              ? formats[item.format]
              : count(item)}
          </span>
        </p>
        <Button
          size="icon"
          variant="ghost"
          aria-label={
            quick
              ? `Mark ${title} read`
              : complete
                ? `Edit completed title ${title}`
                : `Update progress for ${title}`
          }
          disabled={busy}
          onClick={quick ? () => markRead(item) : edit}
        >
          {quick ? (
            <CircleIcon aria-hidden="true" />
          ) : complete ? (
            <CheckCircleIcon weight="fill" aria-hidden="true" />
          ) : (
            <PencilSimpleIcon aria-hidden="true" />
          )}
        </Button>
      </div>
    </li>
  )
}
