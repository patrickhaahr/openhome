import { useEffect, useState } from "react"
import { Link } from "@tanstack/react-router"
import { sheetActions, sheetLink } from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { resolveIntegration, type Provider } from "@/lib/integrations"
import { count, nameOf, statuses } from "@/lib/reading"
import { loadReading } from "@/lib/reading.functions"
import { loadWatchlists } from "@/lib/watchlist.functions"

type Conflict = {
  entry: string
  id: string
  title: string
  detail: string
  editionMismatch: boolean
}

async function conflicts(
  owner: string,
  provider: Provider
): Promise<Conflict[] | null> {
  if (provider === "trakt") {
    const data = await loadWatchlists()

    if (data.state === "unavailable" || data.unavailableOwners.includes(owner))
      return null
    const entries = new Map(data.entries.map((entry) => [entry.id, entry]))

    return data.tracking.flatMap((row) => {
      const item = entries.get(row.entry_id)

      if (
        item?.owner_id !== owner ||
        row.conflict === null ||
        row.conflict_id === null
      )
        return []

      return [
        {
          entry: item.id,
          id: row.conflict_id,
          title: item.title,
          detail: row.conflict,
          editionMismatch: false,
        },
      ]
    })
  }

  const data = await loadReading(owner)

  if (data.state === "unavailable" || data.owner?.id !== owner) return null
  const service = data.connections?.find((item) => item.provider === provider)

  if (service === undefined) return null
  const entries = new Map(data.entries.map((entry) => [entry.id, entry]))

  return service.conflicts.flatMap((row) => {
    const item = entries.get(row.entry_id)

    if (item === undefined) return []

    const remote = count({
      unit: item.unit,
      progress: row.progress,
      total: null,
    })

    return [
      {
        entry: item.id,
        id: row.conflict_id,
        title: nameOf(item),
        detail:
          row.edition_mismatch === true
            ? `Editions differ. Use Find a match to select Hardcover edition ${row.remote_edition_id ?? "on file"}, or change it on Hardcover.`
            : `OpenHome · ${statuses[item.status]} · ${count(item)}. ${provider === "anilist" ? "AniList" : "Hardcover"} · ${statuses[row.status]} · ${remote}.`,
        editionMismatch: row.edition_mismatch === true,
      },
    ]
  })
}

export function IntegrationConflicts({
  owner,
  provider,
  name,
  refresh,
}: {
  owner: string
  provider: Provider
  name: string
  refresh: () => void
}) {
  const [rows, setRows] = useState<Conflict[] | null>()
  const [revision, setRevision] = useState(0)
  const [pending, setPending] = useState(false)
  const [message, setMessage] = useState("")

  useEffect(() => {
    let current = true
    void conflicts(owner, provider).then((result) => {
      if (current) setRows(result)
    })

    return () => {
      current = false
    }
  }, [owner, provider, revision])

  async function resolve(item: Conflict, choice: "local" | "remote") {
    setPending(true)

    const result = await resolveIntegration(
      owner,
      provider,
      item.entry,
      choice,
      item.id
    )

    setPending(false)
    setMessage(
      result.ok
        ? "Choice saved."
        : "Couldn’t save this choice. Check the latest changes."
    )
    setRevision((value) => value + 1)
    refresh()
  }

  if (rows?.length === 0 && !message) return null

  if (rows === undefined) return <p role="status">Loading changes…</p>

  if (rows === null)
    return (
      <Button
        variant="outline"
        onClick={() => setRevision((value) => value + 1)}
      >
        Retry loading changes
      </Button>
    )

  return (
    <div className="grid gap-3">
      {provider === "trakt" ? (
        <p>
          Use OpenHome to send missing plans and watches to Trakt. Use Trakt to
          skip resending them. Both choices keep watch history.
        </p>
      ) : null}
      {rows.map((item) => (
        <div key={item.id} className="grid gap-2 rounded-tile bg-wash p-4">
          <h3 className="font-semibold wrap-anywhere">{item.title}</h3>
          <p>{item.detail}</p>
          {item.editionMismatch ? (
            <Link
              to="/lists"
              search={{ person: owner, tab: "read" }}
              className={sheetLink}
            >
              Open reading list
            </Link>
          ) : (
            <div className={sheetActions()}>
              <Button
                variant="outline"
                disabled={pending}
                onClick={() => void resolve(item, "local")}
              >
                Use OpenHome
              </Button>
              <Button
                variant="outline"
                disabled={pending}
                onClick={() => void resolve(item, "remote")}
              >
                Use {name}
              </Button>
            </div>
          )}
        </div>
      ))}
      <p role="status" className="empty:hidden">
        {message}
      </p>
    </div>
  )
}
