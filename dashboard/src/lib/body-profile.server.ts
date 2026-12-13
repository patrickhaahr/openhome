import "@tanstack/react-start/server-only"
import { readResponse, saveChange, requestOpenHome } from "./openhome.server"
import {
  bodyWeight,
  profile,
  type BodyCommand,
  type BodyFailure,
  type BodyMutation,
  type BodyRange,
  type BodyState,
} from "./body-profile"

type BodyHistoryQuery = { limit: string; from?: string; to?: string }

function failure(status: number): BodyFailure {
  if (status === 409) return "duplicate-date"

  if (status === 400 || status === 422) return "invalid"

  return "unavailable"
}

export async function readBodyProfile(range: BodyRange): Promise<BodyState> {
  const query: BodyHistoryQuery = { limit: "500" }

  if (range.from !== undefined) query.from = range.from

  if (range.to !== undefined) query.to = range.to

  const [profileResult, historyResult] = await Promise.all([
    requestOpenHome({ path: "/api/profile", method: "GET", timeoutMs: 5000 }),
    requestOpenHome({
      path: "/api/body_weight",
      method: "GET",
      query,
      timeoutMs: 5000,
    }),
  ])

  if (profileResult.state !== "received")
    return { state: "unavailable", reason: profileResult.state }

  if (historyResult.state !== "received")
    return { state: "unavailable", reason: historyResult.state }

  const [configuration, history] = await Promise.all([
    readResponse(profileResult.response, profile, failure),
    readResponse(historyResult.response, bodyWeight.array(), failure),
  ])

  if (configuration.state === "unavailable") return configuration

  if (history.state === "unavailable") return history

  return {
    state: "available",
    profile: configuration.data,
    history: history.data,
  }
}

export async function writeBodyProfile(
  command: BodyCommand
): Promise<BodyMutation> {
  const { kind, ...json } = command

  return saveChange(
    {
      path: kind === "profile" ? "/api/profile" : "/api/body_weight",
      method: kind === "profile" ? "PATCH" : "POST",
      json,
      schema: kind === "profile" ? profile : bodyWeight,
    },
    failure
  )
}
