import { z } from "zod"
import type { ResourceFailure } from "./connection"
import type { HouseholdUser } from "./wishlist"

export const format = z.enum(["book", "novel", "comic", "manga", "light_novel"])

export const unit = z.enum(["page", "chapter", "volume", "issue"])

export const status = z.enum(["planning", "reading", "complete"])

export const formats = {
  book: "Book",
  novel: "Novel",
  comic: "Comic",
  manga: "Manga",
  light_novel: "Light novel",
}

export const sources = {
  anilist: "AniList",
  hardcover: "Hardcover",
  goodreads: "Goodreads",
  metron: "Metron",
}

export const statuses = {
  planning: "Planning",
  reading: "Reading",
  complete: "Complete",
}

const position = z.object({
  status,
  progress: z.int().nonnegative(),
  total: z.int().positive().nullable(),
})

const title = position.extend({
  title: z.string(),
  format,
  unit,
  year: z.int().nullable(),
  issue: z.string().nullable(),
})

export const catalog = z.enum(["hardcover", "anilist", "metron"])

const providerId = z.string().regex(/^[1-9]\d*$/)

const identity = z.object({
  provider: catalog,
  external_id: providerId,
  edition_id: providerId.optional(),
})

export const catalogQuery = z.union([
  z.object({ provider: catalog, q: z.string().trim().min(1).max(500) }),
  identity,
])

const hosts = new Set([
  "s4.anilist.co",
  "assets.hardcover.app",
  "static.metron.cloud",
  "metron.cloud",
])

export function trustedImage(value: string): boolean {
  let url: URL

  try {
    url = new URL(value)
  } catch {
    return false
  }

  return (
    url.protocol === "https:" &&
    hosts.has(url.hostname) &&
    url.port === "" &&
    url.username === "" &&
    url.password === ""
  )
}

const image = z
  .string()
  .refine(
    (value) =>
      /^\/reading-art\/[a-z0-9-]+\.svg$/.test(value) || trustedImage(value)
  )
  .optional()
  .catch(undefined)

const overrides = z.object({
  title: z.string().optional(),
  synopsis: z.string().optional(),
  cover_url: z.string().refine(trustedImage).optional(),
  authors: z.array(z.string()).optional(),
  publisher: z.string().optional(),
})

export const record = identity.extend({
  provider: z.enum([...catalog.options, "goodreads", "manual"]),
  external_id: z.string(),
  title: z.string(),
  format,
  unit,
  year: z.int().optional(),
  issue: z.string().optional(),
  cover_url: image,
  banner_url: image,
  synopsis: z.string().optional(),
  publisher: z.string().optional(),
  release_date: z.string().optional(),
  score: z.number().optional(),
  isbn: z.string().optional(),
  pages: z.int().optional(),
  series: z.string().optional(),
  series_order: z.string().optional(),
  chapters: z.int().optional(),
  volumes: z.int().optional(),
  publishing_status: z.string().optional(),
  edition: z.string().optional(),
  authors: z.array(z.string()).optional(),
  artists: z.array(z.string()).optional(),
  characters: z.array(z.string()).optional(),
  arcs: z.array(z.string()).optional(),
  genres: z.array(z.string()).optional(),
  tags: z.array(z.string()).optional(),
  relations: z.array(z.string()).optional(),
})

export const candidate = record.extend(identity.shape)

export type Metadata = z.infer<typeof record>

export type Candidate = z.infer<typeof candidate>

export type CatalogQuery = z.infer<typeof catalogQuery>

export type Lookup = (query: CatalogQuery) => Promise<Candidate[] | null>

export const entry = title.extend({
  metadata: record.nullish(),
  catalog_applied: z.boolean().optional(),
  overrides: overrides.optional(),
  id: z.uuid(),
  owner_id: z.uuid(),
  source: z.enum([...catalog.options, "goodreads"]).nullable(),
  revision: z.int(),
})

export const readingList = z.object({
  id: z.uuid(),
  owner_id: z.uuid(),
  name: z.string(),
  entry_ids: z.uuid().array(),
  next_id: z.uuid().nullable(),
})

export const library = z.object({
  entries: entry.array(),
  lists: readingList.array(),
})

const service = z.enum(["anilist", "hardcover"])

export const connection = z.object({
  provider: z.enum([...service.options, "metron"]),
  state: z.enum([
    "permission_required",
    "unconfigured",
    "available",
    "connected",
    "retrying",
    "conflict",
    "reauthorize",
  ]),
  last_synced_at: z.string().nullable(),
  conflicts: z.array(
    z.object({
      entry_id: z.uuid(),
      conflict_id: z.string(),
      edition_mismatch: z.boolean().optional(),
      remote_edition_id: z.string().nullish(),
      status,
      progress: z.int(),
    })
  ),
})

export const command = z.discriminatedUnion("action", [
  identity.extend({
    action: z.literal("apply"),
    request_id: z.uuid(),
    list_id: z.uuid().optional(),
    entry_id: z.uuid().optional(),
    revision: z.int().optional(),
    status: status.optional(),
    progress: z.int().nonnegative().optional(),
  }),
  z.object({
    action: z.literal("metadata"),
    id: z.uuid(),
    revision: z.int(),
    overrides,
  }),
  title.extend({
    action: z.literal("add"),
    request_id: z.uuid(),
    list_id: z.uuid().optional(),
  }),
  position.extend({
    action: z.literal("update"),
    id: z.uuid(),
    revision: z.int(),
  }),
  z.object({
    action: z.literal("create"),
    request_id: z.uuid(),
    name: z.string(),
  }),
  z.object({
    action: z.literal("order"),
    id: z.uuid(),
    expected_entry_ids: z.uuid().array(),
    entry_ids: z.uuid().array(),
  }),
  z.object({ action: z.literal("import"), csv: z.string() }),
])

export type ReadingCommand = z.infer<typeof command>

export type Entry = z.infer<typeof entry>

export type ReadingList = z.infer<typeof readingList>

export type Connection = z.infer<typeof connection>

export type ReadingData = z.infer<typeof library> & {
  state: "available"
  owners: HouseholdUser[]
  owner: HouseholdUser | undefined
  connections: Connection[] | null
}

export type ReadingState =
  | ReadingData
  | { state: "unavailable"; reason: ResourceFailure }

export type ReadingReceipt =
  | {
      state: "saved"
      created?: string
      imported?: { added: number; skipped: number }
    }
  | { state: "failed"; reason: ResourceFailure }

export const readingFailure: Record<ResourceFailure, string> = {
  "missing-configuration":
    "Connect OpenHome in Connection before opening your library.",
  "invalid-configuration": "Check the private OpenHome setup in Connection.",
  "rejected-credential": "OpenHome rejected the API key. Check Connection.",
  unreachable: "OpenHome did not respond. Refresh to check your library.",
  unavailable:
    "OpenHome could not confirm the result. Refresh before trying again.",
  invalid:
    "Check the selected edition, details and progress or use a valid Goodreads export.",
  conflict:
    "This item already exists or has changed. Refresh your library and check the latest progress.",
  "not-found":
    "This member, title or list is no longer available. Refresh your library.",
}

export function syncProvider(
  item: Entry | undefined
): "anilist" | "hardcover" | undefined {
  const provider =
    item?.catalog_applied === true
      ? (item.metadata?.provider ?? item.source)
      : item?.source

  return provider === "anilist" || provider === "hardcover"
    ? provider
    : undefined
}

export function nameOf(item: Entry | Metadata): string {
  const display =
    "id" in item
      ? (item.metadata?.title ?? item.overrides?.title ?? item.title)
      : item.title

  return item.issue == null
    ? display
    : `${display} (${item.year}) #${item.issue}`
}

export function count(
  item: Pick<Entry, "unit" | "progress" | "total">
): string {
  return `${item.progress}${item.total === null ? "" : ` of ${item.total}`} ${item.unit}${(item.total ?? item.progress) === 1 ? "" : "s"}`
}

export const lastChapter = 2147483647

const chapterNumber = z.int().positive().max(lastChapter)

export const chapterRequest = z.object({
  owner: z.uuid(),
  id: z.uuid(),
  mark: z
    .object({
      revision: z.int().nonnegative(),
      chapter: chapterNumber,
      completed: z.boolean(),
    })
    .optional(),
})

export const chapters = z.object({
  owner_id: z.uuid(),
  entry_id: z.uuid(),
  revision: z.int().nonnegative(),
  completed: chapterNumber.array(),
  completed_count: z.int().nonnegative(),
  next_chapter: chapterNumber.nullable(),
  total: z.int().positive().nullable(),
})

export type Chapters = z.infer<typeof chapters>

export type ChapterRequest = z.infer<typeof chapterRequest>
