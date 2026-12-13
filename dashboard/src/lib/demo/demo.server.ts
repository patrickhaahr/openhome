import "@tanstack/react-start/server-only"
import { zstdDecompressSync } from "node:zlib"
import { getCookie } from "@tanstack/react-start/server"
import { copenhagenDay } from "../calendar"
import { dataModeCookieName, parseDataMode, type DataMode } from "./data-mode"
import type { Json } from "./date-shift"
import {
  answerFromSnapshot,
  isDemoRoute,
  snapshotFile,
  type DemoRequest,
  type Snapshot,
} from "./snapshot"

let loaded: Promise<Snapshot> | undefined

export function loadSnapshot(): Promise<Snapshot> {
  loaded ??= import("./snapshot.json.zst?url&inline").then(
    ({ default: url }) => {
      const bytes = Buffer.from(url.slice(url.indexOf(",") + 1), "base64")

      return snapshotFile.parse(
        JSON.parse(zstdDecompressSync(bytes).toString())
      )
    }
  )

  return loaded
}

export function dataModeOfRequest(): DataMode {
  try {
    return parseDataMode(getCookie(dataModeCookieName))
  } catch {
    return "live"
  }
}

function reply(status: number, body: Json): Response {
  return Response.json(body, { status })
}

export async function answerDemo(
  request: DemoRequest & { readonly method: string }
): Promise<Response | undefined> {
  if (!isDemoRoute(request.path) || dataModeOfRequest() !== "demo")
    return undefined

  if (request.method !== "GET")
    return reply(405, {
      error: "Demo data is read-only. Switch to live data to save changes.",
    })

  const answer = answerFromSnapshot(
    await loadSnapshot(),
    request,
    copenhagenDay(new Date())
  )

  return answer.state === "found"
    ? reply(200, answer.body)
    : reply(404, { error: "Demo data has nothing for this request." })
}
