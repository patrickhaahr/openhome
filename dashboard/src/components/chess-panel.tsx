import { ArrowLeftIcon } from "@phosphor-icons/react/dist/csr/ArrowLeft"
import { ArrowRightIcon } from "@phosphor-icons/react/dist/csr/ArrowRight"
import { WarningCircleIcon } from "@phosphor-icons/react/dist/csr/WarningCircle"
import { OpenConnectionLink } from "@/components/control-alert"
import { Button } from "@/components/ui/button"
import {
  colorNames,
  describeMove,
  failureCopy,
  isSetupFailure,
  playUci,
  themeLabel,
  type ChessFailure,
  type Color,
  type Position,
  type PuzzleKind,
} from "@/lib/chess"
import { isStale, type Feedback, type Game } from "@/lib/chess-game"

const results = {
  won: "Lichess recorded a win.",
  lost: "Lichess recorded a loss.",
  unknown: "Lichess did not confirm the result. Check your puzzle history.",
  unsent: "This result was not sent to Lichess.",
}

export function Aside({
  game,
  loading,
  loadFailure,
  reveal,
  retry,
  load,
  step,
}: {
  game: Game
  loading: PuzzleKind | undefined
  loadFailure: { kind: PuzzleKind; reason: ChessFailure } | undefined
  reveal: () => void
  retry: () => void
  load: (kind: PuzzleKind) => void
  step: (step: number) => void
}): React.JSX.Element {
  const { puzzle, feedback, player, review } = game
  const checking = feedback.kind === "checking"
  const rated = game.kind === "rated"
  const next = rated ? "rated" : "next"

  return (
    <aside
      aria-labelledby="chess-heading"
      className="grid min-w-0 content-start gap-6 tablet:max-w-sm"
    >
      <header className="grid gap-2">
        <p className="text-small font-medium tracking-nav text-muted-ink">
          {game.kind === "daily"
            ? "Daily puzzle"
            : rated
              ? "Rated session"
              : "Puzzle"}{" "}
          · Rating{" "}
          <span className="tracking-figure text-ink tabular-nums">
            {puzzle.rating}
          </span>
        </p>
        {game.kind === "next" ? (
          <p className="text-small text-muted-ink">
            {puzzle.personalized === true
              ? "Personalized by Lichess"
              : "Guest puzzle"}{" "}
            · Unrated practice
          </p>
        ) : null}
        <h2
          id="chess-heading"
          className="text-title leading-heading font-medium tracking-title text-balance"
        >
          {feedback.kind === "solved"
            ? "Solved"
            : review !== undefined
              ? "Solution"
              : `${colorNames[player]} to move`}
        </h2>
        {puzzle.themes.length === 0 ? null : (
          <ul aria-label="Themes" className="flex flex-wrap gap-1.5">
            {puzzle.themes.slice(0, 6).map((theme) => (
              <li
                key={theme}
                className="rounded-full bg-wash px-3 py-1 text-label font-medium"
              >
                {themeLabel(theme)}
              </li>
            ))}
          </ul>
        )}
      </header>

      <Message feedback={feedback} player={player} retry={retry} />

      {game.rating === undefined ? null : (
        <p role="status" className="text-small font-medium">
          {results[game.rating]}
        </p>
      )}

      {review === undefined ? null : <Review game={game} step={step} />}

      <div className="flex flex-wrap gap-3">
        {feedback.kind === "solved" ||
        feedback.kind === "unconfirmed" ||
        review !== undefined ? (
          <Button
            size="plate-lg"
            disabled={loading !== undefined}
            data-outcome={loading === next ? "pending" : undefined}
            onClick={() => load(next)}
          >
            {loading === next ? "Loading…" : "Next puzzle"}
          </Button>
        ) : (
          <>
            <Button
              size="plate-lg"
              variant="outline"
              disabled={checking || loading !== undefined}
              onClick={reveal}
            >
              Show solution
            </Button>
            <Button
              size="plate-lg"
              variant="ghost"
              disabled={checking || loading !== undefined}
              data-outcome={loading === next ? "pending" : undefined}
              onClick={() => load(next)}
            >
              {loading === next ? "Loading…" : "Skip"}
            </Button>
          </>
        )}
        {game.kind === "next" ? (
          <Button
            size="plate-lg"
            variant="ghost"
            disabled={checking || loading !== undefined}
            onClick={() => load("daily")}
          >
            {loading === "daily" ? "Loading…" : "Daily puzzle"}
          </Button>
        ) : null}
      </div>

      {rated || puzzle.rated_available === true ? (
        <div className="grid justify-items-start gap-2 border-t border-input pt-4">
          <p id="rated-terms" className="text-small text-muted-ink">
            Rated puzzles affect your Lichess rating. The first wrong legal move
            or revealing the solution counts as a loss. Skipping and leaving
            submit nothing.
          </p>
          <Button
            aria-describedby="rated-terms"
            variant="outline"
            disabled={checking || loading !== undefined}
            onClick={() => load(rated ? "daily" : "rated")}
          >
            {rated ? "End rated session" : "Start rated session"}
          </Button>
        </div>
      ) : null}

      {loadFailure === undefined ? null : (
        <Notice
          reason={loadFailure.reason}
          lead="Could not load another puzzle."
        />
      )}
    </aside>
  )
}

function Message({
  feedback,
  player,
  retry,
}: {
  feedback: Feedback
  player: Color
  retry: () => void
}): React.JSX.Element {
  let text: string

  switch (feedback.kind) {
    case "ready":
      text = `Find the best move for ${colorNames[player]}. Tap a piece, then its square.`
      break
    case "checking":
    case "good":
    case "wrong":
      text = feedback.text
      break
    case "solved":
      text = feedback.missed
        ? "Puzzle complete, after a miss along the way."
        : "Every move was right. Puzzle complete."
      break
    case "revealed":
      text =
        "Step through the line Lichess expected. This puzzle no longer takes guesses."
      break
    case "unconfirmed":
      text =
        "The reply was lost. Check your Lichess history before continuing. This attempt won’t be retried."
      break
    case "failed":
      text = ""
  }

  return (
    <div className="grid gap-3">
      {feedback.kind === "failed" ? (
        <Notice
          reason={feedback.reason}
          lead={
            feedback.retry === "guess"
              ? "Your move was not checked."
              : "The solution did not load."
          }
          action={
            <Button size="sm" onClick={retry}>
              {isStale(feedback.reason) ? "Load the puzzle again" : "Try again"}
            </Button>
          }
        />
      ) : (
        <p
          data-slot="chess-feedback"
          data-kind={feedback.kind}
          className="flex items-start gap-2 text-body-lg leading-prose text-pretty data-[kind=checking]:text-muted-ink data-[kind=ready]:text-muted-ink data-[kind=wrong]:text-danger"
        >
          {feedback.kind === "solved" || feedback.kind === "good" ? (
            <span
              aria-hidden="true"
              className="mt-chess-bullet size-2.5 shrink-0 rounded-full bg-sun"
            />
          ) : null}
          {text}
        </p>
      )}
      <p
        className="sr-only"
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {feedback.kind === "failed"
          ? `${failureCopy[feedback.reason].tag}. ${failureCopy[feedback.reason].detail}`
          : feedback.kind === "solved"
            ? `Solved. ${text}`
            : text}
      </p>
    </div>
  )
}

function Review({
  game,
  step,
}: {
  game: Game
  step: (step: number) => void
}): React.JSX.Element | null {
  const { review, start, player } = game

  if (review === undefined) return null
  const positions: Position[] = [start]

  for (const move of review.moves)
    positions.push(playUci(positions.at(-1) ?? start, move))

  return (
    <div className="grid gap-3">
      <ol aria-label="Solution line" className="flex flex-wrap gap-1.5">
        {review.moves.map((move, at) => {
          const before = positions[at] ?? start
          const mine = before.turn === player

          return (
            <li key={`${move}-${at}`}>
              <Button
                size="sm"
                variant={at + 1 === review.step ? "default" : "outline"}
                aria-current={at + 1 === review.step ? "step" : undefined}
                aria-label={`Move ${at + 1}: ${describeMove(before, move)}`}
                onClick={() => step(at + 1)}
              >
                <span className={mine ? "" : "text-muted-ink"}>
                  {move.slice(0, 2)}–{move.slice(2, 4)}
                  {move[4] === undefined ? "" : `=${move[4].toUpperCase()}`}
                </span>
              </Button>
            </li>
          )
        })}
      </ol>
      <div className="flex gap-2">
        <Button
          size="icon-lg"
          variant="outline"
          disabled={review.step === 0}
          title="Previous move"
          onClick={() => step(review.step - 1)}
        >
          <ArrowLeftIcon aria-hidden="true" />
          <span className="sr-only">Previous move</span>
        </Button>
        <Button
          size="icon-lg"
          variant="outline"
          disabled={review.step >= review.moves.length}
          title="Next move"
          onClick={() => step(review.step + 1)}
        >
          <ArrowRightIcon aria-hidden="true" />
          <span className="sr-only">Next move</span>
        </Button>
        <p
          className="self-center pl-2 text-small tracking-figure text-muted-ink tabular-nums"
          aria-live="polite"
        >
          Move {review.step} of {review.moves.length}
        </p>
      </div>
    </div>
  )
}

function Notice({
  reason,
  lead,
  action,
}: {
  reason: ChessFailure
  lead: string
  action?: React.ReactNode
}): React.JSX.Element {
  const { tag, detail } = failureCopy[reason]

  return (
    <div
      data-slot="chess-notice"
      className="grid justify-items-start gap-2 rounded-plate bg-wash px-4 py-3"
    >
      <span className="inline-flex items-center gap-1.5 text-small font-semibold tracking-nav text-danger">
        <WarningCircleIcon size={18} weight="fill" aria-hidden="true" />
        {tag}
      </span>
      <p className="text-small leading-prose text-pretty">
        {lead} {detail}
      </p>
      <div className="flex flex-wrap gap-2">
        {action}
        {isSetupFailure(reason) ? <OpenConnectionLink /> : null}
      </div>
    </div>
  )
}

export function Unavailable({
  failure,
  loading,
  retry,
}: {
  failure: { kind: PuzzleKind; reason: ChessFailure }
  loading: PuzzleKind | undefined
  retry: (kind: PuzzleKind) => void
}): React.JSX.Element {
  const { tag, detail } = failureCopy[failure.reason]

  return (
    <div
      data-slot="chess-unavailable"
      className="grid min-h-page-fill content-center justify-items-start gap-6"
    >
      <h2 className="text-title leading-heading font-medium tracking-title">
        No puzzle right now
      </h2>
      <p className="max-w-xl text-body-lg leading-prose text-pretty">
        <span className="font-semibold text-danger">{tag}. </span>
        <span className="text-muted-ink">
          {detail} No board is shown until Lichess sends a real puzzle.
        </span>
      </p>
      <div className="flex flex-wrap gap-3">
        <Button
          size="plate-lg"
          disabled={loading !== undefined}
          onClick={() => retry(failure.kind)}
        >
          {loading === undefined ? "Try again" : "Loading…"}
        </Button>
        {failure.kind === "daily" ? null : (
          <Button
            size="plate-lg"
            variant="outline"
            disabled={loading !== undefined}
            onClick={() => retry("daily")}
          >
            Daily puzzle
          </Button>
        )}
        {isSetupFailure(failure.reason) ? <OpenConnectionLink /> : null}
      </div>
    </div>
  )
}
