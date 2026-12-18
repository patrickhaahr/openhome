import "@tanstack/react-start/server-only"
import { z } from "zod"
import {
  readResource,
  readResponse,
  requestOpenHome,
  resourceFailure,
  decodeJson,
} from "./openhome.server"
import { householdUser } from "./wishlist"
import {
  candidate,
  chapters,
  type ChapterRequest,
  connection,
  entry,
  library,
  readingList,
  type Candidate,
  type CatalogQuery,
  type ReadingCommand,
  type ReadingReceipt,
  type ReadingState,
} from "./reading"

function base(owner: string) {
  return `/api/household-users/${owner}/reading` as const
}

export async function readReading(person?: string): Promise<ReadingState> {
  const members = await readResource(
    "/api/household-users",
    householdUser.array()
  )

  if (members.state === "unavailable") return members
  const owners = members.data
  const owner = owners.find((member) => member.id === person) ?? owners[0]

  if (owner === undefined)
    return {
      state: "available",
      owners,
      owner,
      entries: [],
      lists: [],
      connections: [],
    }
  const path = base(owner.id)

  const [books, services] = await Promise.all([
    readResource(path, library),
    readResource(`${path}/connections`, connection.array()),
  ])

  if (books.state === "unavailable") return books

  return {
    state: "available",
    owners,
    owner,
    ...books.data,
    connections: services.state === "available" ? services.data : null,
  }
}

export async function lookupCatalog(
  owner: string,
  query: CatalogQuery
): Promise<Candidate[] | null> {
  const path = `${base(owner)}/catalog` as const

  if ("q" in query) {
    const result = await readResource(
      path,
      z.object({ results: candidate.array() }),
      query,
      20000
    )

    return result.state === "available" ? result.data.results : null
  }

  const result = await readResource(
    `${path}/${query.provider}/${query.external_id}`,
    candidate,
    query.edition_id === undefined
      ? undefined
      : { edition_id: query.edition_id },
    20000
  )

  return result.state === "available" ? [result.data] : null
}

const created = z.object({ list: readingList, replayed: z.boolean() })

const added = z.object({ entry, replayed: z.boolean() })

const imported = z.object({ added: z.int(), skipped: z.int() })

function request(path: ReturnType<typeof base>, command: ReadingCommand) {
  switch (command.action) {
    case "create":
      return {
        path: `${path}/lists`,
        method: "POST",
        json: { name: command.name, request_id: command.request_id },
        schema: created,
      } as const
    case "apply":
    case "add": {
      const { action: _action, ...json } = command

      return {
        path: `${path}/${command.action === "apply" ? "catalog/apply" : "entries"}`,
        method: "POST",
        json,
        schema: added,
      } as const
    }

    case "metadata":
    case "update": {
      const { action: _action, id, ...json } = command

      return {
        path: `${path}/entries/${id}${command.action === "metadata" ? "/metadata" : ""}`,
        method: "PATCH",
        json,
        schema: entry,
      } as const
    }

    case "order":
      return {
        path: `${path}/lists/${command.id}`,
        method: "PUT",
        json: {
          entry_ids: command.entry_ids,
          expected_entry_ids: command.expected_entry_ids,
        },
        schema: readingList,
      } as const
    case "import":
      return {
        path: `${path}/goodreads`,
        method: "POST",
        json: { csv: command.csv },
        schema: imported,
      } as const
  }
}

export async function writeReading(
  owner: string,
  command: ReadingCommand
): Promise<ReadingReceipt> {
  const change = request(base(owner), command)
  const result = await requestOpenHome({ ...change, timeoutMs: 15000 })

  if (result.state !== "received")
    return { state: "failed", reason: result.state }
  const { response } = result

  if (!response.ok)
    return { state: "failed", reason: resourceFailure(response.status) }

  const schema = change.schema

  const data = await decodeJson<z.infer<typeof schema>>(response, schema)

  if (data === undefined) return { state: "failed", reason: "unavailable" }

  if ("list" in data) return { state: "saved", created: data.list.id }

  if ("added" in data) return { state: "saved", imported: data }

  return { state: "saved" }
}

export async function requestChapters({ owner, id, mark }: ChapterRequest) {
  const path = `${base(owner)}/entries/${id}/chapters` as const

  const schema = chapters.refine(
    (data) => data.owner_id === owner && data.entry_id === id
  )

  if (mark === undefined) return readResource(path, schema)

  const result = await requestOpenHome({
    path,
    method: "PUT",
    json: mark,
    timeoutMs: 5000,
  })

  return result.state === "received"
    ? readResponse(result.response, schema, resourceFailure)
    : ({ state: "unavailable", reason: result.state } as const)
}
