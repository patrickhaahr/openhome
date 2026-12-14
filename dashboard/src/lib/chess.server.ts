import "@tanstack/react-start/server-only"
import {
  chessFailure,
  guessReply,
  puzzle,
  solution,
  type GuessResult,
  type PuzzleKind,
  type PuzzleRead,
  type SolutionResult,
} from "./chess"
import { decodeJson, requestOpenHome } from "./openhome.server"

export async function readPuzzle(kind: PuzzleKind): Promise<PuzzleRead> {
  const result = await requestOpenHome({
    path: `/api/puzzles/${kind}`,
    method: kind === "rated" ? "POST" : "GET",
    timeoutMs: 12000,
  })

  if (result.state !== "received")
    return { state: "unavailable", kind, reason: result.state }

  const { response } = result

  if (!response.ok) {
    await response.body?.cancel()

    return {
      state: "unavailable",
      kind,
      reason: chessFailure(response.status),
    }
  }

  const data = await decodeJson(response, puzzle)

  return data === undefined
    ? { state: "unavailable", kind, reason: "unavailable" }
    : { state: "ready", kind, puzzle: data }
}

export async function sendGuess(
  id: string,
  moves: string[]
): Promise<GuessResult> {
  const result = await requestOpenHome({
    path: `/api/puzzles/${encodeURIComponent(id)}/guess`,
    method: "POST",
    json: { moves },
    timeoutMs: 12000,
  })

  if (result.state !== "received")
    return { state: "failed", reason: result.state }

  const { response } = result

  if (!response.ok) {
    await response.body?.cancel()

    return { state: "failed", reason: chessFailure(response.status) }
  }

  const reply = await decodeJson(response, guessReply)

  return reply === undefined
    ? { state: "failed", reason: "unavailable" }
    : { state: "answered", reply }
}

export async function readSolution(
  id: string,
  rated = false
): Promise<SolutionResult> {
  const result = await requestOpenHome({
    path: `/api/puzzles/${encodeURIComponent(id)}/solution`,
    method: rated ? "POST" : "GET",
    timeoutMs: 12000,
  })

  if (result.state !== "received")
    return { state: "failed", reason: result.state }

  const { response } = result

  if (!response.ok) {
    await response.body?.cancel()

    return { state: "failed", reason: chessFailure(response.status) }
  }

  const data = await decodeJson(response, solution)

  return data === undefined
    ? { state: "failed", reason: "unavailable" }
    : { state: "ready", ...data }
}
