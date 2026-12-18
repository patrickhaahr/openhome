import { useId, useState } from "react"
import { Link } from "@tanstack/react-router"
import { field, fieldHint } from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import type {
  Tracking,
  WatchlistCommand,
  WatchlistEntry,
} from "@/lib/watchlist"

export function WatchProgress({
  entry,
  tracking,
  unavailable,
  busy,
  save,
}: {
  entry: WatchlistEntry
  tracking: Tracking | undefined
  unavailable: boolean
  busy: boolean
  save: (command: WatchlistCommand, saved: string) => Promise<boolean>
}): React.JSX.Element {
  const id = useId()
  const [season, setSeason] = useState("")
  const [episode, setEpisode] = useState("")
  const episodes = tracking?.episodes ?? []

  const duplicate = episodes.some(
    (item) =>
      item.season === Number(season) &&
      item.episode === Number(episode) &&
      season !== ""
  )

  return (
    <>
      {unavailable ? (
        <p role="status">Watch history is unavailable. Refresh to try again.</p>
      ) : tracking !== undefined && tracking.conflict !== null ? (
        <Link
          to="/settings/integrations"
          search={{ owner: entry.owner_id }}
          className="rounded-tile bg-wash p-4 underline"
        >
          Review Trakt conflict in Integrations
        </Link>
      ) : null}
      {entry.kind === "series" ? (
        <section
          className="grid gap-3 rounded-tile bg-wash p-4"
          aria-label="Episode history"
        >
          <h3 className="text-control font-medium">
            Episodes watched
            {unavailable ? null : (
              <span className="ml-2 text-muted-ink tabular-nums">
                {episodes.length}
              </span>
            )}
          </h3>
          {episodes.length === 0 ? null : (
            <ul
              className="flex max-h-32 flex-wrap gap-2 overflow-auto"
              aria-label="Watched episodes"
            >
              {episodes.map((item) => (
                <li
                  className="rounded-full bg-wash-strong px-3 py-1 text-small tabular-nums"
                  key={`${item.season}:${item.episode}`}
                >
                  S{item.season} E{item.episode}
                </li>
              ))}
            </ul>
          )}
          <p className={fieldHint}>
            Log each episode you watched. Season 0 specials stay local.
            Completing the series won’t mark episodes watched.
          </p>
          <form
            className="grid grid-cols-2 gap-3"
            aria-label="Log an episode"
            onSubmit={(event) => {
              event.preventDefault()

              if (busy || duplicate) return
              void save(
                {
                  action: "episode",
                  owner_id: entry.owner_id,
                  entry_id: entry.id,
                  season: Number(season),
                  episode: Number(episode),
                },
                `Logged season ${season}, episode ${episode}.`
              ).then((saved) => {
                if (saved) setEpisode("")
              })
            }}
          >
            <div className={field()}>
              <label htmlFor={id}>Season</label>
              <Input
                id={id}
                type="number"
                min={0}
                max={65535}
                inputMode="numeric"
                required
                value={season}
                disabled={busy}
                onChange={(event) => setSeason(event.target.value)}
              />
            </div>
            <div className={field()}>
              <label htmlFor={id + "-episode"}>Episode</label>
              <Input
                id={id + "-episode"}
                type="number"
                min={1}
                max={65535}
                inputMode="numeric"
                required
                value={episode}
                disabled={busy}
                onChange={(event) => setEpisode(event.target.value)}
              />
            </div>
            <Button
              type="submit"
              className="col-span-2"
              size="key"
              disabled={busy || duplicate}
            >
              {duplicate ? "Already watched" : "Log episode"}
            </Button>
          </form>
        </section>
      ) : null}
    </>
  )
}
