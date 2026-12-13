import { PieceGlyph } from "@/components/chess-board"
import { Button } from "@/components/ui/button"
import type { Color, PieceType } from "@/lib/chess"

const promotionChoices = ["q", "r", "b", "n"] as const

const promotionNames = {
  q: "Queen",
  r: "Rook",
  b: "Bishop",
  n: "Knight",
} as const satisfies Record<Exclude<PieceType, "k" | "p">, string>

export function Promotion({
  color,
  choose,
  cancel,
}: {
  color: Color
  choose: (type: PieceType) => void
  cancel: () => void
}): React.JSX.Element {
  return (
    <div
      role="dialog"
      aria-modal="false"
      aria-label="Promote pawn to"
      data-slot="chess-promotion"
      className="absolute inset-0 z-2 grid place-items-center rounded-chess-board bg-scrim"
      onKeyDown={(event) => {
        if (event.key === "Escape") cancel()
      }}
    >
      <div className="grid justify-items-center gap-3 rounded-panel bg-ground p-5">
        <p className="text-control font-medium">Promote pawn to</p>
        <div className="flex gap-2">
          {promotionChoices.map((type) => (
            <Button
              key={type}
              size="icon-lg"
              variant="tone"
              className="size-18"
              autoFocus={type === "q"}
              onClick={() => choose(type)}
            >
              <PieceGlyph piece={{ color, type }} className="size-14" />
              <span className="sr-only">{promotionNames[type]}</span>
            </Button>
          ))}
        </div>
        <Button size="sm" variant="ghost" onClick={cancel}>
          Cancel
        </Button>
      </div>
    </div>
  )
}
