import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { guessInput, kindInput, solutionInput } from "./chess"

export const getPuzzle = createServerFn({ method: "GET" })
  .validator(kindInput)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readPuzzle } = await import("./chess.server")

    return readPuzzle(data.kind)
  })

export const guessPuzzle = createServerFn({ method: "POST" })
  .validator(guessInput)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { sendGuess } = await import("./chess.server")

    return sendGuess(data.id, data.moves)
  })

export const getSolution = createServerFn({ method: "GET" })
  .validator(solutionInput)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readSolution } = await import("./chess.server")

    return readSolution(data.id)
  })

export const startRatedPuzzle = createServerFn({ method: "POST" }).handler(
  async () => {
    setResponseHeader("Cache-Control", "no-store")
    const { readPuzzle } = await import("./chess.server")

    return readPuzzle("rated")
  }
)

export const revealRatedPuzzle = createServerFn({ method: "POST" })
  .validator(solutionInput)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { readSolution } = await import("./chess.server")

    return readSolution(data.id, true)
  })
