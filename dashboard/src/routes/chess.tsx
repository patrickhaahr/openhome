import { createFileRoute } from "@tanstack/react-router"
import { ChessPuzzle, type ChessSources } from "@/components/chess-puzzle"
import { PageHead } from "@/components/page-head"
import {
  getPuzzle,
  getSolution,
  guessPuzzle,
  startRatedPuzzle,
  revealRatedPuzzle,
} from "@/lib/chess.functions"
import { features } from "@/lib/features"

const chess = features[10] satisfies { id: "chess" }

const sources: ChessSources = {
  load: (kind) =>
    kind === "rated" ? startRatedPuzzle() : getPuzzle({ data: { kind } }),
  guess: (id, moves) => guessPuzzle({ data: { id, moves } }),
  solution: (id, rated) =>
    rated ? revealRatedPuzzle({ data: { id } }) : getSolution({ data: { id } }),
}

export const Route = createFileRoute("/chess")({
  head: () => ({ meta: [{ title: `${chess.title} · OpenHome` }] }),
  loader: () => getPuzzle({ data: { kind: "daily" } }),
  headers: () => ({ "Cache-Control": "no-store" }),
  component: ChessPage,
})

function ChessPage(): React.JSX.Element {
  const initial = Route.useLoaderData()

  return (
    <div data-slot="chess-page" className="grid min-h-page-fill content-center">
      <PageHead title={chess.title} />
      <ChessPuzzle initial={initial} sources={sources} />
    </div>
  )
}
