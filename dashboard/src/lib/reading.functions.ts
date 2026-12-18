import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { z } from "zod"
import { personSearch } from "./lists"
import {
  catalogQuery,
  chapterRequest,
  command,
  type ReadingState,
} from "./reading"

const getReading = createServerFn({ method: "GET" })
  .validator(personSearch)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readReading } = await import("./reading.server")

    return readReading(data.person)
  })

export async function loadReading(
  person: string | undefined
): Promise<ReadingState> {
  try {
    return await getReading({ data: { person } })
  } catch {
    return { state: "unavailable", reason: "unreachable" }
  }
}

export const changeReading = createServerFn({ method: "POST" })
  .validator(z.object({ owner: z.uuid(), command }))
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { writeReading } = await import("./reading.server")

    return writeReading(data.owner, data.command)
  })

export const searchCatalog = createServerFn({ method: "GET" })
  .validator(z.object({ owner: z.uuid(), query: catalogQuery }))
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { lookupCatalog } = await import("./reading.server")

    return lookupCatalog(data.owner, data.query)
  })

export const readingChapters = createServerFn({ method: "POST" })
  .validator(chapterRequest)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { requestChapters } = await import("./reading.server")

    return requestChapters(data)
  })
