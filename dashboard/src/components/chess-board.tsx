import { useRef, useState } from "react"
import {
  colorNames,
  files,
  pieceNames,
  squareName,
  type Color,
  type Piece,
  type PieceType,
  type Position,
} from "@/lib/chess"

const glyphs: Record<PieceType, string> = {
  k: "♚︎",
  q: "♛︎",
  r: "♜︎",
  b: "♝︎",
  n: "♞︎",
  p: "♟︎",
}

const symbolFonts =
  "'Apple Symbols', 'Segoe UI Symbol', 'Noto Sans Symbols 2', 'DejaVu Sans', serif"

export function PieceGlyph({
  piece,
  className,
}: {
  piece: Piece
  className?: string
}): React.JSX.Element {
  const white = piece.color === "w"

  return (
    <svg
      viewBox="0 0 100 100"
      className={className}
      aria-hidden="true"
      focusable="false"
    >
      <text
        x="50"
        y="84"
        textAnchor="middle"
        fontSize="88"
        fontFamily={symbolFonts}
        fill={white ? "var(--color-chess-white)" : "var(--color-chess-black)"}
        stroke={white ? "var(--color-chess-black)" : "var(--color-chess-white)"}
        strokeWidth={white ? 5 : 2.5}
        strokeLinejoin="round"
        paintOrder="stroke"
      >
        {glyphs[piece.type]}
      </text>
    </svg>
  )
}

function stepFrom(
  key: string,
  row: number,
  column: number
): number | undefined {
  const at = row * 8 + column

  switch (key) {
    case "ArrowUp":
      return row > 0 ? at - 8 : at
    case "ArrowDown":
      return row < 7 ? at + 8 : at
    case "ArrowLeft":
      return column > 0 ? at - 1 : at
    case "ArrowRight":
      return column < 7 ? at + 1 : at
    case "Home":
      return row * 8
    case "End":
      return row * 8 + 7
    default:
      return undefined
  }
}

export type SquareMark = "selected" | "trace" | "refused" | "arrived"

function squareLabel(index: number, piece: Piece | null | undefined): string {
  const name = squareName(index)

  return piece === null || piece === undefined
    ? `${name}, empty`
    : `${name}, ${colorNames[piece.color].toLowerCase()} ${pieceNames[piece.type]}`
}

export function ChessBoard({
  position,
  orientation,
  marks,
  disabled,
  label,
  onSquare,
}: {
  position: Position
  orientation: Color
  marks: ReadonlyMap<number, SquareMark>
  disabled: boolean
  label: string
  onSquare: (index: number) => void
}): React.JSX.Element {
  const order = Array.from({ length: 64 }, (_, at) =>
    orientation === "w" ? at : 63 - at
  )

  const [focusAt, setFocusAt] = useState(() => order[52] ?? 0)
  const buttons = useRef(new Map<number, HTMLButtonElement>())

  function move(event: React.KeyboardEvent, index: number): void {
    const at = order.indexOf(index)
    const row = Math.floor(at / 8)
    const column = at % 8

    const next = stepFrom(event.key, row, column)

    if (next === undefined) return
    event.preventDefault()
    const square = order[next] ?? index
    setFocusAt(square)
    buttons.current.get(square)?.focus()
  }

  return (
    <div
      role="group"
      aria-label={label}
      data-slot="chess-board"
      data-orientation={orientation}
      className="grid aspect-square w-chess-board touch-manipulation grid-cols-8 grid-rows-8 overflow-hidden rounded-chess-board select-none"
    >
      {order.map((index, at) => {
        const piece = position.squares[index]
        const dark = (Math.floor(index / 8) + (index % 8)) % 2 === 1
        const mark = marks.get(index)
        const bottomRow = at >= 56
        const leftColumn = at % 8 === 0

        return (
          <button
            key={index}
            ref={(element) => {
              if (element === null) buttons.current.delete(index)
              else buttons.current.set(index, element)
            }}
            type="button"
            data-square={squareName(index)}
            data-dark={dark}
            data-mark={mark}
            aria-label={squareLabel(index, piece)}
            aria-pressed={mark === "selected"}
            aria-disabled={disabled}
            tabIndex={index === focusAt ? 0 : -1}
            onFocus={() => setFocusAt(index)}
            onKeyDown={(event) => move(event, index)}
            onClick={() => {
              if (!disabled) onSquare(index)
            }}
            className="group/square relative grid min-h-0 min-w-0 place-items-center bg-chess-light outline-none focus-visible:z-1 focus-visible:outline-3 focus-visible:-outline-offset-3 focus-visible:outline-chess-black aria-disabled:cursor-default data-[dark=true]:bg-chess-dark data-[mark=arrived]:bg-chess-trace data-[mark=refused]:bg-chess-refused data-[mark=selected]:bg-chess-mark data-[mark=trace]:bg-chess-trace"
          >
            {leftColumn ? (
              <span
                aria-hidden="true"
                className="pointer-events-none absolute top-chess-coord-y left-chess-coord-x z-1 text-chess-label leading-none font-semibold text-chess-black/60 group-data-[dark=true]/square:text-chess-white/90"
              >
                {8 - Math.floor(index / 8)}
              </span>
            ) : null}
            {bottomRow ? (
              <span
                aria-hidden="true"
                className="pointer-events-none absolute right-chess-coord-x bottom-chess-coord-y z-1 text-chess-label leading-none font-semibold text-chess-black/60 group-data-[dark=true]/square:text-chess-white/90"
              >
                {files[index % 8]}
              </span>
            ) : null}
            {piece === null || piece === undefined ? null : (
              <PieceGlyph
                piece={piece}
                className={
                  "relative size-[88%] " +
                  (mark === "refused"
                    ? "motion-safe:animate-chess-refuse"
                    : mark === "arrived"
                      ? "motion-safe:animate-chess-arrive"
                      : "")
                }
              />
            )}
          </button>
        )
      })}
    </div>
  )
}
