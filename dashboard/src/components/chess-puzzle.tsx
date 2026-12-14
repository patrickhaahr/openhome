import { useRef, useState } from "react"
import { ChessBoard, type SquareMark } from "@/components/chess-board"
import { Aside, Unavailable } from "@/components/chess-panel"
import { Promotion } from "@/components/chess-promotion"
import {
  colorNames,
  describeMove,
  needsPromotion,
  parseFen,
  playUci,
  squareIndex,
  squareName,
  type ChessFailure,
  type GuessResult,
  type PuzzleKind,
  type PuzzleRead,
  type SolutionResult,
} from "@/lib/chess"
import { isStale, lostRead, startGame, type Game } from "@/lib/chess-game"

export type ChessSources = {
  load: (kind: PuzzleKind) => Promise<PuzzleRead>
  guess: (id: string, moves: string[]) => Promise<GuessResult>
  solution: (id: string, rated: boolean) => Promise<SolutionResult>
}

export function ChessPuzzle({
  initial,
  sources,
}: {
  initial: PuzzleRead
  sources: ChessSources
}): React.JSX.Element {
  const [game, setGame] = useState<Game | undefined>(() =>
    initial.state === "ready" ? startGame(initial) : undefined
  )

  const [loadFailure, setLoadFailure] = useState<
    { kind: PuzzleKind; reason: ChessFailure } | undefined
  >(() =>
    initial.state === "unavailable"
      ? { kind: initial.kind, reason: initial.reason }
      : initial.state === "ready" && parseFen(initial.puzzle.fen) === undefined
        ? { kind: initial.kind, reason: "unavailable" }
        : undefined
  )

  const [loading, setLoading] = useState<PuzzleKind | undefined>()
  const busy = useRef(false)

  async function load(kind: PuzzleKind): Promise<void> {
    if (busy.current) return

    if (game?.kind === "rated" && kind === "daily") {
      setGame(initial.state === "ready" ? startGame(initial) : undefined)
      setLoadFailure(
        initial.state === "unavailable"
          ? { kind: initial.kind, reason: initial.reason }
          : undefined
      )

      return
    }

    busy.current = true
    setLoading(kind)
    const read = await sources.load(kind).catch(() => lostRead(kind))
    busy.current = false
    setLoading(undefined)

    if (read.state === "unavailable") {
      setLoadFailure({ kind, reason: read.reason })

      return
    }

    const next = startGame(read)

    if (next === undefined) {
      setLoadFailure({ kind, reason: "unavailable" })

      return
    }

    setLoadFailure(undefined)
    setGame(next)
  }

  async function submit(current: Game, move: string): Promise<void> {
    if (busy.current) return
    busy.current = true
    const shown = playUci(current.position, move)
    const tried = describeMove(current.position, move)

    setGame({
      ...current,
      position: shown,
      lastMove: move,
      selected: undefined,
      promotion: undefined,
      refused: undefined,
      pendingGuess: move,
      feedback: { kind: "checking", text: `Checking ${tried.toLowerCase()}…` },
    })

    const result = await sources
      .guess(current.puzzle.id, [...current.line, move])
      .catch((): GuessResult => ({ state: "failed", reason: "unreachable" }))

    busy.current = false

    if (result.state === "failed") {
      setGame({
        ...current,
        selected: undefined,
        promotion: undefined,
        pendingGuess: current.kind === "rated" ? undefined : move,
        feedback:
          current.kind === "rated"
            ? { kind: "unconfirmed" }
            : { kind: "failed", reason: result.reason, retry: "guess" },
      })

      return
    }

    const { reply } = result

    if (!reply.correct) {
      setGame({
        ...current,
        selected: undefined,
        promotion: undefined,
        refused: squareIndex(move.slice(2, 4)),
        pendingGuess: undefined,
        missed: current.missed || reply.illegal !== true,
        rating: current.rating ?? reply.rating,
        feedback: {
          kind: "wrong",
          text:
            reply.illegal === true
              ? "That move is illegal. Try another."
              : `${tried} is not the move. Try another, or reveal the solution.`,
        },
      })

      return
    }

    const served = parseFen(reply.fen)

    const line =
      reply.reply === null
        ? [...current.line, move]
        : [...current.line, move, reply.reply]

    const settled =
      served ?? (reply.reply === null ? shown : playUci(shown, reply.reply))

    if (reply.solved) {
      setGame({
        ...current,
        line,
        position: settled,
        lastMove: reply.reply ?? move,
        selected: undefined,
        promotion: undefined,
        refused: undefined,
        pendingGuess: undefined,
        rating: current.rating ?? reply.rating,
        feedback: { kind: "solved", missed: current.missed },
      })

      return
    }

    const answer =
      reply.reply === null
        ? ""
        : ` ${colorNames[shown.turn]} answers: ${describeMove(shown, reply.reply).toLowerCase()}.`

    setGame({
      ...current,
      line,
      position: settled,
      lastMove: reply.reply ?? move,
      selected: undefined,
      promotion: undefined,
      refused: undefined,
      pendingGuess: undefined,
      feedback: {
        kind: "good",
        text: `Good move.${answer} Find the next one.`,
      },
    })
  }

  async function reveal(current: Game): Promise<void> {
    if (busy.current) return
    busy.current = true
    setGame({
      ...current,
      selected: undefined,
      promotion: undefined,
      feedback: { kind: "checking", text: "Fetching the solution…" },
    })

    const result = await sources
      .solution(current.puzzle.id, current.kind === "rated")
      .catch((): SolutionResult => ({ state: "failed", reason: "unreachable" }))

    busy.current = false

    if (result.state === "failed") {
      setGame({
        ...current,
        selected: undefined,
        promotion: undefined,
        feedback:
          current.kind === "rated"
            ? { kind: "unconfirmed" }
            : { kind: "failed", reason: result.reason, retry: "solution" },
      })

      return
    }

    setGame({
      ...current,
      selected: undefined,
      promotion: undefined,
      refused: undefined,
      pendingGuess: undefined,
      position: current.start,
      lastMove: undefined,
      review: { moves: result.moves, step: 0 },
      rating: current.rating ?? result.rating,
      feedback: { kind: "revealed" },
    })
  }

  function tap(current: Game, index: number): void {
    const piece = current.position.squares[index]

    const own =
      piece !== null && piece !== undefined && piece.color === current.player

    if (current.selected === undefined) {
      if (own) setGame({ ...current, selected: index, refused: undefined })

      return
    }

    if (index === current.selected) {
      setGame({ ...current, selected: undefined, promotion: undefined })

      return
    }

    if (own) {
      setGame({
        ...current,
        selected: index,
        promotion: undefined,
        refused: undefined,
      })

      return
    }

    if (needsPromotion(current.position, current.selected, index)) {
      setGame({ ...current, promotion: { from: current.selected, to: index } })

      return
    }

    void submit(current, `${squareName(current.selected)}${squareName(index)}`)
  }

  if (game === undefined) {
    return (
      <Unavailable
        failure={loadFailure ?? { kind: "daily", reason: "unavailable" }}
        loading={loading}
        retry={(kind) => void load(kind)}
      />
    )
  }

  const reviewing = game.review

  const shownPosition =
    reviewing === undefined
      ? game.position
      : reviewing.moves.slice(0, reviewing.step).reduce(playUci, game.start)

  const reviewMove =
    reviewing === undefined || reviewing.step === 0
      ? undefined
      : reviewing.moves[reviewing.step - 1]

  const marks = new Map<number, SquareMark>()
  const trace = reviewMove ?? game.lastMove

  if (trace !== undefined) {
    marks.set(squareIndex(trace.slice(0, 2)), "trace")
    marks.set(squareIndex(trace.slice(2, 4)), "arrived")
  }

  if (game.selected !== undefined) marks.set(game.selected, "selected")

  if (game.refused !== undefined) marks.set(game.refused, "refused")

  const finished =
    game.feedback.kind === "solved" ||
    game.feedback.kind === "unconfirmed" ||
    reviewing !== undefined

  const checking = game.feedback.kind === "checking"

  const boardLocked =
    finished ||
    checking ||
    loading !== undefined ||
    game.promotion !== undefined

  return (
    <div
      data-slot="chess"
      data-state={game.feedback.kind}
      className="grid min-w-0 items-start justify-center gap-board tablet:grid-cols-chess"
    >
      <div className="relative grid min-w-0 justify-items-center">
        <ChessBoard
          key={game.puzzle.id}
          position={shownPosition}
          orientation={game.player}
          marks={marks}
          disabled={boardLocked}
          label={`Puzzle board, ${colorNames[game.player]} at the bottom. ${
            boardLocked ? "" : "Choose a piece, then the square to move it to."
          }`}
          onSquare={(index) => tap(game, index)}
        />
        {game.promotion === undefined ? null : (
          <Promotion
            color={game.player}
            choose={(type) => {
              const { from, to } = game.promotion ?? { from: 0, to: 0 }
              void submit(game, `${squareName(from)}${squareName(to)}${type}`)
            }}
            cancel={() =>
              setGame({ ...game, promotion: undefined, selected: undefined })
            }
          />
        )}
      </div>
      <Aside
        game={game}
        loading={loading}
        loadFailure={loadFailure}
        reveal={() => void reveal(game)}
        retry={() => {
          if (game.feedback.kind !== "failed") return

          if (isStale(game.feedback.reason)) {
            void load(game.kind)

            return
          }

          if (game.feedback.retry === "solution") {
            void reveal(game)

            return
          }

          const move = game.pendingGuess

          if (move !== undefined)
            void submit({ ...game, pendingGuess: undefined }, move)
        }}
        load={(kind) => void load(kind)}
        step={(step) =>
          setGame({
            ...game,
            review:
              game.review === undefined ? undefined : { ...game.review, step },
          })
        }
      />
    </div>
  )
}
