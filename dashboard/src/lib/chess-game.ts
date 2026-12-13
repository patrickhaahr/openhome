import {
  parseFen,
  type ChessFailure,
  type Color,
  type Position,
  type GuessReply,
  type Puzzle,
  type PuzzleKind,
  type PuzzleRead,
} from "./chess"

export type Feedback =
  | { kind: "ready" }
  | { kind: "checking"; text: string }
  | { kind: "good"; text: string }
  | { kind: "wrong"; text: string }
  | { kind: "failed"; reason: ChessFailure; retry: "guess" | "solution" }
  | { kind: "solved"; missed: boolean }
  | { kind: "revealed" }
  | { kind: "unconfirmed" }

export type Game = {
  puzzle: Puzzle
  kind: PuzzleKind
  start: Position
  player: Color
  line: string[]
  position: Position
  lastMove: string | undefined
  selected: number | undefined
  promotion: { from: number; to: number } | undefined
  refused: number | undefined
  pendingGuess: string | undefined
  missed: boolean
  rating: GuessReply["rating"]
  feedback: Feedback
  review: { moves: string[]; step: number } | undefined
}

export function startGame(
  read: Extract<PuzzleRead, { state: "ready" }>
): Game | undefined {
  const start = parseFen(read.puzzle.fen)

  if (start === undefined) return undefined

  return {
    puzzle: read.puzzle,
    kind: read.kind,
    start,
    player: start.turn,
    line: [],
    position: start,
    lastMove: undefined,
    selected: undefined,
    promotion: undefined,
    refused: undefined,
    pendingGuess: undefined,
    missed: false,
    rating: undefined,
    feedback: { kind: "ready" },
    review: undefined,
  }
}

export const lostRead = (kind: PuzzleKind): PuzzleRead => ({
  state: "unavailable",
  kind,
  reason: "unreachable",
})

export const isStale = (reason: ChessFailure): boolean =>
  reason === "illegal" || reason === "not-found"
