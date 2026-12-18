import { useId, useState } from "react"
import { BookmarkSimpleIcon } from "@phosphor-icons/react/dist/csr/BookmarkSimple"
import { CalendarBlankIcon } from "@phosphor-icons/react/dist/csr/CalendarBlank"
import { CheckCircleIcon } from "@phosphor-icons/react/dist/csr/CheckCircle"
import { MagnifyingGlassIcon } from "@phosphor-icons/react/dist/csr/MagnifyingGlass"
import { PlayIcon } from "@phosphor-icons/react/dist/csr/Play"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { DetailActions, PersonDisc, Segments } from "@/components/list-parts"
import {
  factTerm,
  factValue,
  facts,
  field,
  linkInput,
  mediaMeta,
  sheetActions,
  sheetBody,
  sheetName,
  sheetNotes,
  sheetOwner,
} from "@/components/sheet-parts"
import {
  MediaResults,
  useMediaSearch,
  type SearchMedia,
} from "@/components/watch-add"
import {
  KindGlyph,
  TmdbCredits,
  WatchlistPoster,
} from "@/components/watchlist-poster"
import { formatDay, trimText } from "@/lib/lists"
import { cn } from "@/lib/utils"
import { WatchProgress } from "@/components/watch-episodes"
import type {
  Tracking,
  WatchlistCommand,
  WatchlistEntry,
} from "@/lib/watchlist"
import type { HouseholdUser } from "@/lib/wishlist"

const statuses = [
  {
    value: "planned",
    label: "Planned",
    icon: <BookmarkSimpleIcon size={18} aria-hidden="true" />,
  },
  {
    value: "watching",
    label: "Watching",
    icon: <PlayIcon size={18} aria-hidden="true" />,
  },
  {
    value: "completed",
    label: "Completed",
    icon: <CheckCircleIcon size={18} aria-hidden="true" />,
  },
] as const satisfies ReadonlyArray<{
  value: WatchlistEntry["status"]
  label: string
  icon: React.ReactNode
}>

export function WatchDetail({
  entry,
  tracking,
  unavailable,
  owner,
  busy,
  search,
  save,
  done,
}: {
  entry: WatchlistEntry
  tracking: Tracking | undefined
  unavailable: boolean
  owner: HouseholdUser
  busy: boolean
  search: SearchMedia
  save: (command: WatchlistCommand, saved: string) => Promise<boolean>
  done: () => void
}): React.JSX.Element {
  const id = useId()
  const [mode, setMode] = useState<"view" | "dates" | "find" | "delete">("view")

  const [added, setAdded] = useState(entry.date_added)
  const [completed, setCompleted] = useState(entry.completion_date ?? "")
  const [query, setQuery] = useState(entry.title)
  const finder = useMediaSearch(search, [entry.kind])
  const target = { owner_id: owner.id, entry_id: entry.id }

  return (
    <div className={sheetBody()}>
      <div className="grid grid-cols-lists-aside-36 items-start gap-5 max-sm:grid-cols-lists-aside-28">
        <WatchlistPoster title={entry.title} path={entry.poster_path} />
        <div className="grid justify-items-start gap-2">
          <p className={sheetOwner}>
            <PersonDisc name={owner.name} />
            {owner.name}
          </p>
          <p className={sheetName} aria-hidden="true">
            {entry.title}
          </p>
          <p className={mediaMeta}>
            <KindGlyph kind={entry.kind} />
            {entry.release_date === null ? null : (
              <span className="tracking-figure tabular-nums">
                {entry.release_date.slice(0, 4)}
              </span>
            )}
          </p>
          {entry.overview === null ? null : (
            <p className={sheetNotes({ tone: "quiet" })}>{entry.overview}</p>
          )}
        </div>
      </div>
      <Segments
        label="Status"
        value={entry.status}
        options={statuses}
        disabled={busy}
        choose={(status) => {
          if (status !== entry.status)
            void save(
              { action: "edit", ...target, status },
              `${entry.title} is now ${status}.`
            )
        }}
      />
      {mode === "view" ? (
        <WatchProgress
          entry={entry}
          tracking={tracking}
          unavailable={unavailable}
          busy={busy}
          save={save}
        />
      ) : null}
      {mode === "dates" ? (
        <form
          className="grid grid-cols-lists-fit-40 gap-4"
          aria-label="Change dates"
          onSubmit={(event) => {
            event.preventDefault()

            void save(
              {
                action: "edit",
                ...target,
                date_added: added === entry.date_added ? undefined : added,
                completion_date:
                  entry.status === "completed" &&
                  completed !== "" &&
                  completed !== entry.completion_date
                    ? completed
                    : undefined,
              },
              "Dates saved."
            ).then((saved) => {
              if (saved) setMode("view")
            })
          }}
        >
          <label className={field()} htmlFor={`${id}-added`}>
            <span>Added</span>
            <Input
              id={`${id}-added`}
              type="date"
              value={added}
              required
              disabled={busy}
              onChange={(event) => setAdded(event.target.value)}
            />
          </label>
          {entry.status === "completed" ? (
            <label className={field()} htmlFor={`${id}-completed`}>
              <span>Completed</span>
              <Input
                id={`${id}-completed`}
                type="date"
                min={added}
                value={completed}
                disabled={busy}
                onChange={(event) => setCompleted(event.target.value)}
              />
            </label>
          ) : null}
          <div className={cn(sheetActions(), "col-span-full")}>
            <Button type="submit" size="key" disabled={busy}>
              Save dates
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="key"
              disabled={busy}
              onClick={() => setMode("view")}
            >
              Cancel
            </Button>
          </div>
        </form>
      ) : (
        <dl className={facts()}>
          <div>
            <dt className={factTerm}>Added</dt>
            <dd className={cn(factValue, "tracking-figure tabular-nums")}>
              <time dateTime={entry.date_added}>
                {formatDay(entry.date_added)}
              </time>
            </dd>
          </div>
          {entry.completion_date === null ? null : (
            <div>
              <dt className={factTerm}>Completed</dt>
              <dd className={cn(factValue, "tracking-figure tabular-nums")}>
                <time dateTime={entry.completion_date}>
                  {formatDay(entry.completion_date)}
                </time>
              </dd>
            </div>
          )}
          <Button
            className="ml-auto"
            variant="outline"
            size="key-icon"
            title="Change dates"
            disabled={busy}
            onClick={() => {
              setAdded(entry.date_added)
              setCompleted(entry.completion_date ?? "")
              setMode("dates")
            }}
          >
            <CalendarBlankIcon size={20} aria-hidden="true" />
            <span className="sr-only">Change dates</span>
          </Button>
        </dl>
      )}
      {mode === "find" ? (
        <div className="grid gap-4">
          <label className={field()} htmlFor={`${id}-find`}>
            <span>Find details on TMDB</span>
            <span className={linkInput}>
              <MagnifyingGlassIcon size={22} aria-hidden="true" />
              <Input
                id={`${id}-find`}
                type="search"
                value={query}
                autoFocus
                maxLength={200}
                onChange={(event) => {
                  setQuery(event.target.value)
                  finder.type(event.target.value)
                }}
              />
            </span>
          </label>
          <MediaResults
            found={finder.found}
            disabled={busy}
            pick={(result) => {
              void save(
                { action: "enrich", ...target, tmdb_id: result.tmdb_id },
                "Details added. Status and dates are unchanged."
              ).then((saved) => {
                if (saved) setMode("view")
              })
            }}
          />
        </div>
      ) : null}
      <DetailActions
        busy={busy}
        confirming={mode === "delete"}
        setMode={setMode}
        label="Delete entry"
        question={`Delete “${entry.title}” from ${owner.name}’s watchlist?`}
        remove={() =>
          save({ action: "remove", ...target }, `${entry.title} deleted.`)
        }
        done={done}
      >
        {mode === "find" ? null : (
          <Button
            variant="outline"
            size="key"
            disabled={busy}
            onClick={() => {
              setQuery(entry.title)
              finder.type(trimText(entry.title))
              setMode("find")
            }}
          >
            <MagnifyingGlassIcon size={18} aria-hidden="true" />
            {entry.tmdb_id === null ? "Find details" : "Change details"}
          </Button>
        )}
      </DetailActions>
      {entry.tmdb_id === null && mode !== "find" ? null : <TmdbCredits />}
    </div>
  )
}
