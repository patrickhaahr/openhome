import { useEffect, useRef, useState } from "react"
import { CaretLeftIcon } from "@phosphor-icons/react/dist/csr/CaretLeft"
import { CaretRightIcon } from "@phosphor-icons/react/dist/csr/CaretRight"
import { fieldHint } from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { lastChapter, type Chapters } from "@/lib/reading"
import { readingChapters } from "@/lib/reading.functions"

const pageSize = 8

function firstOnPage(chapter: number): number {
  return chapter - ((chapter - 1) % pageSize)
}

type State =
  | { kind: "loading" | "unavailable" | "conflict" }
  | { kind: "ready" | "saving"; data: Chapters }

export function ReadingChapters({
  owner,
  id,
}: {
  owner: string
  id: string
}): React.JSX.Element {
  const [state, setState] = useState<State>({ kind: "loading" })
  const [start, setStart] = useState(1)
  const grid = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (state.kind !== "loading") return
    let cancelled = false
    void readingChapters({ data: { owner, id } })
      .then((result) => {
        if (cancelled) return

        if (result.state === "unavailable") {
          setState({ kind: "unavailable" })

          return
        }

        setStart(firstOnPage(result.data.next_chapter ?? 1))
        setState({ kind: "ready", data: result.data })
      })
      .catch(() => {
        if (!cancelled) setState({ kind: "unavailable" })
      })

    return () => {
      cancelled = true
    }
  }, [owner, id, state.kind])

  async function mark(chapter: number, completed: boolean): Promise<void> {
    if (state.kind !== "ready") return
    const { data } = state
    setState({ kind: "saving", data })

    try {
      const result = await readingChapters({
        data: {
          owner,
          id,
          mark: { revision: data.revision, chapter, completed },
        },
      })

      if (result.state === "available") {
        setState({ kind: "ready", data: result.data })
      } else {
        setState({
          kind: result.reason === "conflict" ? "conflict" : "unavailable",
        })
      }
    } catch {
      setState({ kind: "unavailable" })
    }
  }

  function jump(chapter: number): void {
    setStart(firstOnPage(chapter))
    requestAnimationFrame(() =>
      grid.current
        ?.querySelector<HTMLInputElement>(`input[value="${chapter}"]`)
        ?.focus()
    )
  }

  if (state.kind === "loading") return <p role="status">Loading chapters…</p>

  if (!("data" in state))
    return (
      <div role="alert" className="flex flex-wrap items-center gap-2">
        {state.kind === "conflict"
          ? "Chapters changed elsewhere. Reload before editing."
          : "Couldn’t confirm chapter marks."}
        <Button variant="outline" onClick={() => setState({ kind: "loading" })}>
          Reload chapters
        </Button>
      </div>
    )

  const { completed, completed_count, total, next_chapter } = state.data
  const limit = Math.min(lastChapter, total ?? lastChapter)
  const last = Math.max(limit, completed.at(-1) ?? 0)
  const first = Math.min(start, firstOnPage(last))
  const end = Math.min(first + pageSize - 1, last)
  const saving = state.kind === "saving"

  return (
    <section
      aria-label="Chapters"
      className="grid min-w-0 gap-3 rounded-plate bg-wash p-4 tabular-nums"
    >
      <div className="flex flex-wrap items-center justify-between gap-1">
        <div>
          <h4 className="font-semibold">Chapters</h4>
          <p role="status" className={fieldHint}>
            {saving
              ? "Saving…"
              : `${completed_count}${total === null || last > limit ? "" : ` of ${total}`} checked`}
          </p>
        </div>
        {next_chapter === null ? null : (
          <Button variant="outline" onClick={() => jump(next_chapter)}>
            Resume at {next_chapter}
          </Button>
        )}
      </div>
      <div
        ref={grid}
        className={
          end < 1000 ? "grid grid-cols-4 gap-2" : "grid grid-cols-2 gap-2"
        }
      >
        {Array.from({ length: end - first + 1 }, (_, index) => {
          const chapter = first + index
          const checked = completed.includes(chapter)

          return (
            <label
              key={chapter}
              className="flex min-h-11 cursor-pointer items-center justify-center gap-1.5 rounded-plate bg-ground px-1 text-small font-medium has-checked:bg-ink has-checked:text-ground has-focus:outline-2 has-focus:outline-offset-2 has-focus:outline-ring has-disabled:cursor-default has-disabled:opacity-40 has-aria-disabled:cursor-wait has-aria-disabled:opacity-50"
            >
              <input
                type="checkbox"
                value={chapter}
                checked={checked}
                aria-disabled={saving}
                disabled={!checked && chapter > limit}
                className="size-4 shrink-0 accent-sun"
                onChange={(event) => void mark(chapter, event.target.checked)}
              />
              <span>
                <span className="sr-only">Chapter </span>
                {chapter}
              </span>
            </label>
          )
        })}
      </div>
      <form
        className="flex min-w-0 items-center gap-1"
        onSubmit={(event) => {
          event.preventDefault()
          jump(Number(new FormData(event.currentTarget).get("chapter")))
          event.currentTarget.reset()
        }}
      >
        <Button
          type="button"
          size="icon"
          variant="ghost"
          aria-label="Previous chapters"
          disabled={first === 1}
          onClick={() => setStart(first - pageSize)}
        >
          <CaretLeftIcon aria-hidden="true" />
        </Button>
        <Input
          aria-label="Jump to chapter"
          placeholder="Chapter"
          type="number"
          inputMode="numeric"
          name="chapter"
          min={1}
          max={last}
          required
        />
        <Button type="submit" variant="outline" size="icon">
          Go
        </Button>
        <Button
          type="button"
          size="icon"
          variant="ghost"
          aria-label="Next chapters"
          disabled={end === last}
          onClick={() => setStart(end + 1)}
        >
          <CaretRightIcon aria-hidden="true" />
        </Button>
      </form>
      {completed.length > 12 ? (
        <details className="text-small">
          <summary className="cursor-pointer py-2 font-medium">
            Completed chapters
          </summary>
          {completed.join(", ")}
        </details>
      ) : completed.length > 0 ? (
        <p className="text-small">Completed · {completed.join(", ")}</p>
      ) : null}
      <p className={fieldHint}>
        Only in OpenHome. Your progress and status stay the same.
      </p>
    </section>
  )
}
