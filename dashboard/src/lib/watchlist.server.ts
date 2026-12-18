import "@tanstack/react-start/server-only"
import { z } from "zod"
import {
  createReader,
  requestOpenHome,
  readResponse,
  resourceFailure,
  saveChange,
  type Change,
} from "./openhome.server"
import { householdUser } from "./wishlist"
import {
  watchlistEntry,
  tracking,
  imdbReport,
  type ImdbRequest,
  type ImdbResult,
  mediaMetadata,
  mediaSearch,
  type MediaSearchResult,
  type WatchlistCommand,
  type WatchlistFailure,
  type WatchlistMutation,
  type WatchlistState,
} from "./watchlist"

function reason(status: number): WatchlistFailure {
  return status === 503 ? "tmdb-unavailable" : resourceFailure(status)
}

const read = createReader(reason)

export async function readWatchlists(): Promise<WatchlistState> {
  const [owners, entries] = await Promise.all([
    read("/api/household-users", householdUser.array()),
    read("/api/watchlist/entries", watchlistEntry.array()),
  ])

  if (owners.state !== "available") return owners

  if (entries.state !== "available") return entries

  const ids = [...new Set(entries.data.map((entry) => entry.owner_id))]

  const snapshots = await Promise.all(
    ids.map(async (owner) => ({ owner, result: await readTracking(owner) }))
  )

  return {
    state: "available",
    owners: owners.data,
    entries: entries.data,
    tracking: snapshots.flatMap(({ result }) =>
      result.state === "available" ? result.data : []
    ),
    unavailableOwners: snapshots.flatMap(({ owner, result }) =>
      result.state === "unavailable" ? [owner] : []
    ),
  }
}

export function readTracking(owner: string) {
  return read(
    `/api/household-users/${owner}/watchlist/tracking`,
    tracking.array()
  )
}

export async function importImdb({
  owner_id,
  csv,
  apply,
}: ImdbRequest): Promise<ImdbResult> {
  const result = await requestOpenHome({
    path: `/api/household-users/${owner_id}/watchlist/imdb`,
    method: "POST",
    json: { csv, apply },
    timeoutMs: 90000,
  })

  return result.state === "received"
    ? readResponse(result.response, imdbReport, reason)
    : { state: "unavailable", reason: result.state }
}

export async function writeWatchlist(
  command: WatchlistCommand
): Promise<WatchlistMutation> {
  const path =
    `/api/household-users/${command.owner_id}/watchlist/entries/${command.action === "add" ? "" : command.entry_id}` as const

  let request: Change

  switch (command.action) {
    case "add":
      request = {
        path: "/api/watchlist/entries",
        method: "POST",
        schema: z.object({ entry: watchlistEntry, replayed: z.boolean() }),
        json: {
          owner_id: command.owner_id,
          kind: command.kind,
          title: command.title,
          request_id: command.request_id,
          tmdb_id: command.tmdb_id,
        },
      }
      break
    case "edit":
      request = {
        path,
        method: "PATCH",
        schema: watchlistEntry,
        json: {
          status: command.status,
          date_added: command.date_added,
          completion_date: command.completion_date,
        },
      }
      break
    case "enrich":
      request = {
        path: `${path}/metadata`,
        method: "POST",
        json: { tmdb_id: command.tmdb_id },
        schema: watchlistEntry,
      }
      break
    case "episode":
      request = {
        path: `${path}/episodes`,
        method: "POST",
        json: { season: command.season, episode: command.episode },
        schema: tracking,
      }
      break
    case "remove":
      request = { path, method: "DELETE" }
      break
  }

  return saveChange(request, reason)
}

export async function searchWatchlistMedia(
  input: z.infer<typeof mediaSearch>
): Promise<MediaSearchResult> {
  const result = await read(
    "/api/watchlist/search",
    mediaMetadata.array(),
    input
  )

  return result.state === "available"
    ? { state: "available", results: result.data }
    : { state: "unavailable" }
}
