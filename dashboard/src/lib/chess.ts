import { z } from "zod"
import type { ConnectionFailure } from "./connection"

const uci = z.string().regex(/^[a-h][1-8][a-h][1-8][qrbn]?$/)

const fen = z.string().min(15).max(100)

export const puzzle = z.object({
  id: z.string().min(1).max(40),
  fen,
  personalized: z.boolean().optional(),
  rated_available: z.boolean().optional(),
  rating: z.number().int().nonnegative(),
  themes: z.array(z.string().max(60)).max(30),
})

const rating = z.enum(["won", "lost", "unknown", "unsent"]).optional()

export const guessReply = z.object({
  correct: z.boolean(),
  solved: z.boolean(),
  reply: uci.nullable(),
  illegal: z.boolean().optional(),
  rating,
  fen,
})

export const solution = z.object({ moves: z.array(uci).min(1).max(99), rating })

export type Puzzle = z.infer<typeof puzzle>

export type GuessReply = z.infer<typeof guessReply>

export type PuzzleKind = "daily" | "next" | "rated"

export type ChessFailure =
  | ConnectionFailure
  | "lichess-access"
  | "rate-limited"
  | "not-found"
  | "illegal"
  | "upstream-failed"

export type PuzzleRead =
  | { state: "ready"; kind: PuzzleKind; puzzle: Puzzle }
  | { state: "unavailable"; kind: PuzzleKind; reason: ChessFailure }

export type GuessResult =
  | { state: "answered"; reply: GuessReply }
  | { state: "failed"; reason: ChessFailure }

export type SolutionResult =
  | ({ state: "ready" } & z.infer<typeof solution>)
  | { state: "failed"; reason: ChessFailure }

export const puzzleId = z.string().regex(/^[A-Za-z0-9_-]{1,40}$/)

export const guessInput = z.object({
  id: puzzleId,
  moves: z.array(uci).min(1).max(99),
})

export const solutionInput = z.object({ id: puzzleId })

export const kindInput = z.object({ kind: z.enum(["daily", "next"]) })

export function chessFailure(status: number): ChessFailure {
  if (status === 424) return "lichess-access"

  if (status === 429) return "rate-limited"

  if (status === 404) return "not-found"

  if (status === 400 || status === 422) return "illegal"

  if (status === 502 || status === 503 || status === 504)
    return "upstream-failed"

  return "unavailable"
}

export const failureCopy: Record<
  ChessFailure,
  { tag: string; detail: string }
> = {
  "missing-configuration": {
    tag: "Not set up",
    detail: "Connect OpenHome to load chess puzzles.",
  },
  "invalid-configuration": {
    tag: "Check setup",
    detail:
      "The OpenHome connection needs a correction. Open Connection for setup help.",
  },
  "rejected-credential": {
    tag: "Key rejected",
    detail: "OpenHome rejected the API key. Open Connection for setup help.",
  },
  unreachable: {
    tag: "Offline",
    detail: "OpenHome is unreachable. Check the connection and try again.",
  },
  unavailable: {
    tag: "Not responding",
    detail: "OpenHome could not answer just now. Try again in a moment.",
  },
  "lichess-access": {
    tag: "Lichess access expired",
    detail:
      "Renew the Lichess puzzle token on the server. Daily puzzles still work.",
  },
  "rate-limited": {
    tag: "Slow down",
    detail: "Lichess is limiting requests. Wait a minute, then try again.",
  },
  "not-found": {
    tag: "Puzzle expired",
    detail:
      "OpenHome no longer holds this puzzle. Load it again to keep solving.",
  },
  illegal: {
    tag: "Out of step",
    detail:
      "OpenHome did not accept this move line. Load the puzzle again to restart it.",
  },
  "upstream-failed": {
    tag: "Lichess silent",
    detail:
      "OpenHome could not get an answer from Lichess. It may be limiting requests; try again in a minute.",
  },
}

export function isSetupFailure(reason: ChessFailure): boolean {
  return (
    reason === "missing-configuration" ||
    reason === "invalid-configuration" ||
    reason === "rejected-credential"
  )
}

export type Color = "w" | "b"

export type PieceType = "k" | "q" | "r" | "b" | "n" | "p"

export type Piece = { color: Color; type: PieceType }

export type Position = {
  squares: ReadonlyArray<Piece | null>
  turn: Color
  enPassant: string | null
}

export const files = ["a", "b", "c", "d", "e", "f", "g", "h"] as const

export function pieceType(char: string | undefined): PieceType | undefined {
  switch (char) {
    case "k":
    case "q":
    case "r":
    case "b":
    case "n":
    case "p":
      return char
    case undefined:
      return undefined
    default:
      return undefined
  }
}

export function squareName(index: number): string {
  return `${files[index % 8]}${8 - Math.floor(index / 8)}`
}

export function squareIndex(name: string): number {
  const file = name.charCodeAt(0) - 97
  const rank = Number(name[1])

  return (8 - rank) * 8 + file
}

export function parseFen(text: string): Position | undefined {
  const [placement, turn, , enPassant] = text.trim().split(/\s+/)

  if (placement === undefined || (turn !== "w" && turn !== "b"))
    return undefined

  const rows = placement.split("/")

  if (rows.length !== 8) return undefined
  const squares: Array<Piece | null> = []

  for (const row of rows) {
    let width = 0

    for (const char of row) {
      if (/[1-8]/.test(char)) {
        const gap = Number(char)
        squares.push(...Array.from({ length: gap }, () => null))
        width += gap
        continue
      }

      const lower = char.toLowerCase()
      const type = pieceType(lower)

      if (type === undefined) return undefined

      squares.push({ color: char === lower ? "b" : "w", type })
      width += 1
    }

    if (width !== 8) return undefined
  }

  return {
    squares,
    turn,
    enPassant:
      enPassant !== undefined && /^[a-h][36]$/.test(enPassant)
        ? enPassant
        : null,
  }
}

export function playUci(position: Position, move: string): Position {
  const from = squareIndex(move.slice(0, 2))
  const to = squareIndex(move.slice(2, 4))
  const promotion = pieceType(move[4])
  const squares = [...position.squares]
  const piece = squares[from]

  if (piece === null || piece === undefined) return position

  if (piece.type === "k" && Math.abs((to % 8) - (from % 8)) === 2) {
    const kingside = to % 8 === 6
    const rookFrom = kingside ? from + 3 : from - 4
    const rookTo = kingside ? from + 1 : from - 1
    squares[rookTo] = squares[rookFrom] ?? null
    squares[rookFrom] = null
  }

  if (
    piece.type === "p" &&
    from % 8 !== to % 8 &&
    squares[to] === null &&
    position.enPassant === move.slice(2, 4)
  ) {
    squares[piece.color === "w" ? to + 8 : to - 8] = null
  }

  squares[to] =
    promotion === undefined ? piece : { color: piece.color, type: promotion }
  squares[from] = null

  const twoStep = piece.type === "p" && Math.abs(to - from) === 16

  return {
    squares,
    turn: position.turn === "w" ? "b" : "w",
    enPassant: twoStep ? squareName((from + to) / 2) : null,
  }
}

export function needsPromotion(
  position: Position,
  from: number,
  to: number
): boolean {
  const piece = position.squares[from]

  if (piece?.type !== "p") return false
  const rank = 8 - Math.floor(to / 8)

  return (
    (piece.color === "w" && rank === 8) || (piece.color === "b" && rank === 1)
  )
}

export const pieceNames: Record<PieceType, string> = {
  k: "king",
  q: "queen",
  r: "rook",
  b: "bishop",
  n: "knight",
  p: "pawn",
}

export const colorNames: Record<Color, string> = { w: "White", b: "Black" }

export function describeMove(position: Position, move: string): string {
  const piece = position.squares[squareIndex(move.slice(0, 2))]
  const target = position.squares[squareIndex(move.slice(2, 4))]

  const name =
    piece === null || piece === undefined ? "Piece" : pieceNames[piece.type]

  const capture =
    target === null || target === undefined
      ? ""
      : ` takes ${pieceNames[target.type]}`

  const promoted = pieceType(move[4])

  const promotion =
    promoted === undefined ? "" : `, promotes to ${pieceNames[promoted]}`

  return `${name.charAt(0).toUpperCase()}${name.slice(1)} ${move.slice(0, 2)} to ${move.slice(2, 4)}${capture}${promotion}`
}

const themeWords = new Map([
  ["mateIn1", "Mate in 1"],
  ["mateIn2", "Mate in 2"],
  ["mateIn3", "Mate in 3"],
  ["mateIn4", "Mate in 4"],
  ["mateIn5", "Mate in 5"],
  ["oneMove", "One move"],
  ["veryLong", "Very long"],
])

export function themeLabel(theme: string): string {
  const known = themeWords.get(theme)

  if (known !== undefined) return known

  const words = theme
    .replace(/([a-z])([A-Z0-9])/g, "$1 $2")
    .toLowerCase()
    .trim()

  return `${words.charAt(0).toUpperCase()}${words.slice(1)}`
}
