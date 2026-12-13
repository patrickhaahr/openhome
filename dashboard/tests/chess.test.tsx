// @vitest-environment happy-dom

import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router"
import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { ChessPuzzle, type ChessSources } from "@/components/chess-puzzle"
import {
  chessFailure,
  parseFen,
  playUci,
  squareIndex,
  themeLabel,
  type GuessResult,
  type PuzzleRead,
} from "@/lib/chess"

const backRank = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1"

const daily: PuzzleRead = {
  state: "ready",
  kind: "daily",
  puzzle: {
    id: "zZ0x1",
    fen: backRank,
    rating: 1520,
    themes: ["mateIn1", "backRankMate", "endgame"],
  },
}

let container: HTMLDivElement

let root: Root

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => {
    root.unmount()
  })
  container.remove()
  vi.unstubAllGlobals()
})

type Calls = { guesses: string[][]; loads: string[]; solutions: number }

async function render(
  initial: PuzzleRead,
  sources: Partial<ChessSources>
): Promise<Calls> {
  const calls: Calls = { guesses: [], loads: [], solutions: 0 }

  const wrapped: ChessSources = {
    load: async (kind) => {
      calls.loads.push(kind)

      return (sources.load ?? (async () => daily))(kind)
    },
    guess: async (id, moves) => {
      calls.guesses.push(moves)

      return (
        sources.guess ??
        (async (): Promise<GuessResult> => ({
          state: "failed",
          reason: "unavailable",
        }))
      )(id, moves)
    },
    solution: async (id, rated) => {
      calls.solutions += 1

      return (
        sources.solution ??
        (async () => ({ state: "failed", reason: "unavailable" }) as const)
      )(id, rated)
    },
  }

  const rootRoute = createRootRoute({
    component: () => <ChessPuzzle initial={initial} sources={wrapped} />,
  })

  const router = createRouter({
    routeTree: rootRoute,
    history: createMemoryHistory({ initialEntries: ["/chess"] }),
  })

  await act(async () => {
    root.render(<RouterProvider router={router} />)
  })
  await act(async () => {
    await router.load()
  })

  return calls
}

const square = (name: string): HTMLButtonElement => {
  const found = container.querySelector<HTMLButtonElement>(
    `[data-square=${name}]`
  )

  if (found === null) throw new Error(`No square ${name}`)

  return found
}

const button = (name: string): HTMLButtonElement => {
  const found = [...container.querySelectorAll("button")].find(
    (element) => element.textContent?.trim() === name
  )

  if (found === undefined) throw new Error(`No button ${name}`)

  return found
}

async function tap(...names: string[]): Promise<void> {
  for (const name of names) await act(async () => square(name).click())
}

const feedback = (): string =>
  container.querySelector("[data-slot=chess-feedback]")?.textContent ?? ""

test("plays UCI moves including castling, en passant and promotion", () => {
  const castle = parseFen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1")

  if (castle === undefined) throw new Error("bad fen")
  const castled = playUci(castle, "e1g1")
  expect(castled.squares[squareIndex("g1")]).toEqual({ color: "w", type: "k" })
  expect(castled.squares[squareIndex("f1")]).toEqual({ color: "w", type: "r" })
  expect(castled.squares[squareIndex("h1")]).toBeNull()
  expect(castled.turn).toBe("b")

  const passant = parseFen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1")

  if (passant === undefined) throw new Error("bad fen")
  const taken = playUci(passant, "e5d6")
  expect(taken.squares[squareIndex("d5")]).toBeNull()
  expect(taken.squares[squareIndex("d6")]).toEqual({ color: "w", type: "p" })

  const promote = parseFen("8/4P3/8/8/8/8/8/k6K w - - 0 1")

  if (promote === undefined) throw new Error("bad fen")
  expect(playUci(promote, "e7e8n").squares[squareIndex("e8")]).toEqual({
    color: "w",
    type: "n",
  })

  expect(parseFen("not a fen")).toBeUndefined()
  expect(themeLabel("backRankMate")).toBe("Back rank mate")
  expect(themeLabel("mateIn2")).toBe("Mate in 2")
  expect(chessFailure(429)).toBe("rate-limited")
})

test("shows the daily puzzle with rating, themes and the side to move at the bottom", async () => {
  await render(daily, {})

  expect(container.textContent).toContain("Daily puzzle")
  expect(container.textContent).toContain("1520")
  expect(container.textContent).toContain("Back rank mate")
  expect(container.textContent).toContain("White to move")
  expect(
    container
      .querySelector("[data-slot=chess-board]")
      ?.getAttribute("data-orientation")
  ).toBe("w")
  expect(square("d1").getAttribute("aria-label")).toBe("d1, white rook")
})

test("a correct move with a reply grows the full line sent with the next guess", async () => {
  const replies: GuessResult[] = [
    {
      state: "answered",
      reply: {
        correct: true,
        solved: false,
        reply: "g8h8",
        fen: "7k/5ppp/8/8/8/8/3R1PPP/6K1 w - - 2 2",
      },
    },
    {
      state: "answered",
      reply: {
        correct: true,
        solved: true,
        reply: null,
        fen: "3R3k/5ppp/8/8/8/8/5PPP/6K1 b - - 3 2",
      },
    },
  ]

  const calls = await render(daily, {
    guess: async () =>
      replies.shift() ?? { state: "failed", reason: "unavailable" },
  })

  await tap("g8")
  expect(square("g8").getAttribute("aria-pressed")).toBe("false")

  await tap("d1", "d2")
  expect(calls.guesses).toEqual([["d1d2"]])
  expect(feedback()).toContain("Good move")
  expect(feedback()).toContain("king g8 to h8")
  expect(square("h8").getAttribute("aria-label")).toBe("h8, black king")

  await tap("d2", "d8")
  expect(calls.guesses.at(-1)).toEqual(["d1d2", "g8h8", "d2d8"])
  expect(
    container.querySelector("[data-slot=chess]")?.getAttribute("data-state")
  ).toBe("solved")
  expect(container.textContent).toContain("Every move was right")
  expect(button("Next puzzle")).toBeDefined()
})

test("a wrong move is refused, the board resets and the miss is not hidden", async () => {
  const calls = await render(daily, {
    guess: async (_, moves) =>
      moves.at(-1) === "d1d8"
        ? {
            state: "answered",
            reply: {
              correct: true,
              solved: true,
              reply: null,
              fen: "3R2k1/5ppp/8/8/8/8/5PPP/6K1 b - - 1 1",
            },
          }
        : {
            state: "answered",
            reply: {
              correct: false,
              solved: false,
              reply: null,
              fen: backRank,
            },
          },
  })

  await tap("d1", "d5")
  expect(calls.guesses).toEqual([["d1d5"]])
  expect(feedback()).toContain("is not the move")
  expect(square("d1").getAttribute("aria-label")).toBe("d1, white rook")
  expect(square("d5").dataset["mark"]).toBe("refused")

  await tap("d1", "d8")
  expect(calls.guesses.at(-1)).toEqual(["d1d8"])
  expect(container.textContent).toContain("after a miss")
})

test("a lost guess can be retried without replaying the board", async () => {
  let fail = true

  const calls = await render(daily, {
    guess: async () =>
      fail
        ? { state: "failed", reason: "unreachable" }
        : {
            state: "answered",
            reply: { correct: true, solved: true, reply: null, fen: backRank },
          },
  })

  await tap("d1", "d8")
  expect(container.textContent).toContain("Your move was not checked")
  expect(square("d1").getAttribute("aria-label")).toBe("d1, white rook")

  fail = false
  await act(async () => button("Try again").click())
  expect(calls.guesses).toEqual([["d1d8"], ["d1d8"]])
  expect(container.textContent).toContain("Solved")
})

test("revealing the solution steps through the line and stops taking guesses", async () => {
  const calls = await render(daily, {
    solution: async () => ({ state: "ready", moves: ["d1d8"] }),
  })

  await act(async () => button("Show solution").click())
  expect(calls.solutions).toBe(1)
  expect(container.textContent).toContain("Move 0 of 1")

  await act(async () =>
    container
      .querySelector<HTMLButtonElement>("button[title='Next move']")
      ?.click()
  )
  expect(square("d8").getAttribute("aria-label")).toBe("d8, white rook")

  await tap("g1", "h1")
  expect(calls.guesses).toEqual([])
})

test("an unavailable puzzle shows no board and recovers on retry", async () => {
  const calls = await render(
    { state: "unavailable", kind: "daily", reason: "rate-limited" },
    {}
  )

  expect(container.querySelector("[data-slot=chess-board]")).toBeNull()
  expect(container.textContent).toContain("Lichess is limiting requests")

  await act(async () => button("Try again").click())
  expect(calls.loads).toEqual(["daily"])
  expect(container.querySelector("[data-slot=chess-board]")).not.toBeNull()
})

test("pawn promotion asks which piece before sending the guess", async () => {
  const calls = await render(
    {
      state: "ready",
      kind: "next",
      puzzle: {
        id: "pr0m0",
        fen: "8/4P3/8/8/8/8/8/k6K w - - 0 1",
        rating: 900,
        themes: [],
      },
    },
    {}
  )

  await tap("e7", "e8")
  expect(calls.guesses).toEqual([])
  expect(container.querySelector("[data-slot=chess-promotion]")).not.toBeNull()

  await act(async () =>
    [...container.querySelectorAll("button")]
      .find((element) => element.textContent?.includes("Knight"))
      ?.click()
  )
  expect(calls.guesses).toEqual([["e7e8n"]])
})

test("personalized practice identifies the source without implying rating changes", async () => {
  await render(
    {
      state: "ready",
      kind: "next",
      puzzle: {
        id: "zZ0x1",
        fen: backRank,
        rating: 1520,
        themes: [],
        personalized: true,
      },
    },
    {}
  )
  expect(container.textContent).toContain("Personalized by Lichess")
  expect(container.textContent).toContain("Unrated practice")
  expect(chessFailure(424)).toBe("lichess-access")
})

const practice: PuzzleRead = {
  state: "ready",
  kind: "daily",
  puzzle: {
    id: "daily",
    fen: backRank,
    rating: 1520,
    themes: [],
    rated_available: true,
  },
}

const rated: PuzzleRead = {
  state: "ready",
  kind: "rated",
  puzzle: {
    id: "00000000-0000-4000-8000-000000000001",
    fen: backRank,
    rating: 1520,
    themes: [],
    rated_available: true,
  },
}

test("rated mode needs consent, keeps the first result and ends locally even when the next load fails", async () => {
  let offline = false

  const calls = await render(practice, {
    load: async (kind) =>
      offline ? { state: "unavailable", kind, reason: "unreachable" } : rated,
    guess: async (_, moves) => {
      const correct = moves[0] === "d1d8"
      const illegal = moves[0] === "d1e2"

      return {
        state: "answered",
        reply: {
          correct,
          solved: correct,
          fen: backRank,
          illegal,
          reply: null,
          rating: illegal ? undefined : "lost",
        },
      }
    },
  })

  expect(calls.loads).toEqual([])
  expect(container.textContent).toContain("counts as a loss")
  await act(async () => button("Start rated session").click())
  await act(async () => button("Skip").click())
  expect(calls.loads).toEqual(["rated", "rated"])
  expect(calls.guesses).toEqual([])
  expect(calls.solutions).toBe(0)
  await tap("d1", "e2")
  expect(feedback()).toContain("illegal")
  expect(container.textContent).not.toContain("recorded a loss")
  await tap("d1", "d2")
  expect(container.textContent).toContain("recorded a loss")
  await tap("d1", "d8")
  expect(feedback()).toContain("after a miss")
  expect(container.textContent).toContain("recorded a loss")
  offline = true
  await act(async () => button("Next puzzle").click())
  expect(container.textContent).toContain("OpenHome is unreachable")
  await act(async () => button("End rated session").click())
  expect(calls.loads).toEqual(["rated", "rated", "rated"])
  expect(container.textContent).toContain("Daily puzzle")
  expect(container.textContent).not.toContain("recorded a loss")
  expect(container.textContent).not.toContain("OpenHome is unreachable")
})

test("rated reveals report uncertain submissions without retrying", async () => {
  const calls = await render(practice, {
    load: async () => rated,
    solution: async (_, isRated) =>
      isRated
        ? { state: "ready", moves: ["d1d8"], rating: "unknown" }
        : { state: "failed", reason: "unreachable" },
  })

  await act(async () => button("Start rated session").click())
  await act(async () => button("Show solution").click())
  expect(container.textContent).toContain("did not confirm")
  expect(container.textContent).toContain("Move 0 of 1")
  await act(async () => button("Next puzzle").click())
  expect(calls.loads).toEqual(["rated", "rated"])
  expect(calls.solutions).toBe(1)
  expect(container.textContent).not.toContain("did not confirm")
})

test("a lost rated response locks the round instead of replaying the guess", async () => {
  const calls = await render(practice, { load: async () => rated })

  await act(async () => button("Start rated session").click())
  await tap("d1", "d8")
  expect(container.textContent).toContain("Check your Lichess history")
  expect(container.textContent).not.toContain("Try again")
  await tap("d1", "d8")
  expect(calls.guesses).toEqual([["d1d8"]])
  await act(async () => button("End rated session").click())
  expect(container.textContent).toContain("Start rated session")
})
