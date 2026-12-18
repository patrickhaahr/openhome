import { z } from "zod"
import type { ResourceFailure, SaveResult } from "./connection"
import type { HouseholdUser } from "./wishlist"

export const watchlistEntry = z.object({
  id: z.uuid(),
  owner_id: z.uuid(),
  kind: z.enum(["movie", "series"]),
  title: z.string(),
  status: z.enum(["planned", "watching", "completed"]),
  date_added: z.iso.date(),
  completion_date: z.iso.date().nullable(),
  tmdb_id: z.number().int().positive().max(Number.MAX_SAFE_INTEGER).nullable(),
  overview: z.string().nullable(),
  poster_path: z
    .string()
    .regex(/^\/[A-Za-z0-9][A-Za-z0-9_.-]*$/)
    .nullable(),
  release_date: z.iso.date().nullable(),
})

export type WatchlistEntry = z.infer<typeof watchlistEntry>

export type WatchlistFailure = ResourceFailure | "tmdb-unavailable"

const episode = z.object({
  season: z.int().min(0).max(65535),
  episode: z.int().min(1).max(65535),
})

export const tracking = z.object({
  entry_id: z.uuid(),
  episodes: episode.array(),
  conflict: z.string().nullable(),
  conflict_id: z.string().nullable(),
})

export type Tracking = z.infer<typeof tracking>

export const watchOwner = z.object({ owner_id: z.uuid() })

export const imdbRequest = watchOwner.extend({
  csv: z.string().min(1).max(1048576),
  apply: z.boolean(),
})

export const imdbReport = z.object({
  added: z.int().nonnegative(),
  rows: z.array(
    z.object({
      title: z.string(),
      imdb_id: z.string(),
      kind: z.enum(["movie", "series", "unsupported"]),
      tmdb_id: z.int().positive().nullable(),
      state: z.enum([
        "ready",
        "duplicate",
        "unsupported",
        "unmatched",
        "added",
      ]),
    })
  ),
})

export type ImdbRequest = z.infer<typeof imdbRequest>

export type ImdbReport = z.infer<typeof imdbReport>

export type ImdbResult =
  | { state: "available"; data: ImdbReport }
  | { state: "unavailable"; reason: WatchlistFailure }

export type ImportImdb = (request: ImdbRequest) => Promise<ImdbResult>

export type WatchlistState =
  | {
      state: "available"
      owners: HouseholdUser[]
      entries: WatchlistEntry[]
      tracking: Tracking[]
      unavailableOwners: string[]
    }
  | { state: "unavailable"; reason: WatchlistFailure }

export const watchlistCommand = z.discriminatedUnion("action", [
  z.object({
    action: z.literal("add"),
    owner_id: z.uuid(),
    kind: z.enum(["movie", "series"]),
    title: z.string(),
    request_id: z.uuid(),
    tmdb_id: z
      .number()
      .int()
      .positive()
      .max(Number.MAX_SAFE_INTEGER)
      .optional(),
  }),
  z.object({
    action: z.literal("edit"),
    owner_id: z.uuid(),
    entry_id: z.uuid(),
    status: watchlistEntry.shape.status.optional(),
    date_added: z.iso.date().optional(),
    completion_date: z.iso.date().nullable().optional(),
  }),
  z.object({
    action: z.literal("enrich"),
    owner_id: z.uuid(),
    entry_id: z.uuid(),
    tmdb_id: z.number().int().positive().max(Number.MAX_SAFE_INTEGER),
  }),
  episode.extend({
    action: z.literal("episode"),
    owner_id: z.uuid(),
    entry_id: z.uuid(),
  }),
  z.object({
    action: z.literal("remove"),
    owner_id: z.uuid(),
    entry_id: z.uuid(),
  }),
])

export type WatchlistCommand = z.infer<typeof watchlistCommand>

export type WatchlistMutation = SaveResult<WatchlistFailure>

export const watchlistFailureMessage: Record<WatchlistFailure, string> = {
  "missing-configuration":
    "Connect OpenHome in Connection before opening watchlists.",
  "invalid-configuration": "Check the private OpenHome setup in Connection.",
  "rejected-credential": "OpenHome rejected the API key. Check Connection.",
  unreachable:
    "The response was lost. Refresh to check whether the change saved. Retrying the same plan will not duplicate it.",
  unavailable:
    "OpenHome could not confirm the result. Refresh before trying again.",
  invalid:
    "Check the title, media type and dates. Completed entries need a real completion date on or after the added date.",
  conflict:
    "This request conflicts with a saved change or its entry was removed. Refresh to check the list before retrying.",
  "tmdb-unavailable":
    "TMDB could not load the title. Choose Another title, then add it by hand as a movie or series.",
  "not-found":
    "This member or plan is no longer available. Refresh to see the current watchlists.",
}

export const mediaMetadata = watchlistEntry
  .pick({
    kind: true,
    title: true,
    overview: true,
    poster_path: true,
    release_date: true,
  })
  .extend({ tmdb_id: z.number().int().positive().max(Number.MAX_SAFE_INTEGER) })

export type MediaMetadata = z.infer<typeof mediaMetadata>

export const mediaSearch = z.object({
  kind: watchlistEntry.shape.kind,
  query: z.string().trim().min(1).max(200),
})

export type MediaSearchResult =
  | { state: "available"; results: MediaMetadata[] }
  | { state: "unavailable" }

export function posterUrl(path: string): string {
  return `https://image.tmdb.org/t/p/w342${path}`
}
