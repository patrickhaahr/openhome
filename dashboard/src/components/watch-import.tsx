import { useId, useState } from "react"
import { PersonKeys } from "@/components/list-parts"
import { field, fieldHint, sheetBody } from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Textarea } from "@/components/ui/textarea"
import {
  watchlistFailureMessage,
  type ImportImdb,
  type ImdbReport,
} from "@/lib/watchlist"
import type { HouseholdUser } from "@/lib/wishlist"

type Stage =
  | { kind: "input" }
  | { kind: "checking" }
  | { kind: "preview"; report: ImdbReport; csv: string }
  | { kind: "adding"; report: ImdbReport }
  | { kind: "added"; report: ImdbReport }
  | { kind: "error"; message: string }

const labels = {
  ready: "Ready",
  duplicate: "Already listed",
  unsupported: "Unsupported type",
  unmatched: "No TMDB match",
  added: "Added",
}

export function WatchImport({
  owners,
  person,
  send,
  refresh,
  done,
}: {
  owners: HouseholdUser[]
  person: string | undefined
  send: ImportImdb
  refresh: () => Promise<void>
  done: () => void
}): React.JSX.Element {
  const id = useId()
  const [selected, select] = useState(person)
  const [stage, setStage] = useState<Stage>({ kind: "input" })
  const owner = owners.find((item) => item.id === selected)
  const report = "report" in stage ? stage.report : undefined
  const ready = report?.rows.filter((row) => row.state === "ready").length ?? 0

  async function submit(form: HTMLFormElement): Promise<void> {
    if (!owner) {
      setStage({ kind: "error", message: "Choose whose watchlist to use." })

      return
    }

    const apply = stage.kind === "preview"
    setStage(
      apply ? { kind: "adding", report: stage.report } : { kind: "checking" }
    )

    try {
      const csv = apply ? stage.csv : await readCsv(form)

      if (csv === undefined || csv.trim() === "") {
        setStage({
          kind: "error",
          message: "Choose one CSV file or paste an export up to 1 MB.",
        })

        return
      }

      const result = await send({ owner_id: owner.id, csv, apply })

      if (result.state === "unavailable") {
        const message =
          result.reason === "invalid"
            ? "Check the CSV headers and the 500-title limit."
            : result.reason === "conflict"
              ? "This preview has changed or expired. Preview the export again."
              : result.reason === "tmdb-unavailable"
                ? "TMDB is unavailable. Try the preview again later."
                : watchlistFailureMessage[result.reason]

        setStage({ kind: "error", message })
      } else if (apply) {
        await refresh()
        setStage({ kind: "added", report: result.data })
      } else {
        setStage({ kind: "preview", csv, report: result.data })
      }
    } catch {
      setStage({
        kind: "error",
        message: apply
          ? "Check the watchlist before retrying. The import may have saved."
          : "Could not preview this file. Check the export and try again.",
      })
    }
  }

  return (
    <form
      className={sheetBody()}
      onSubmit={(event) => {
        event.preventDefault()

        if (
          stage.kind === "input" ||
          stage.kind === "error" ||
          stage.kind === "preview"
        )
          void submit(event.currentTarget)
      }}
    >
      <p className={fieldHint}>
        Export your Watchlist on IMDb. OpenHome matches movies and series by
        IMDb ID through TMDB. This is a one-time import.
      </p>
      <div hidden={report !== undefined}>
        <fieldset
          disabled={stage.kind === "checking" || report !== undefined}
          className="grid min-w-0 gap-4"
        >
          <legend className="mb-2 font-medium">Add plans for</legend>
          <PersonKeys
            owners={owners}
            selected={selected}
            choose={select}
            everyone={false}
            label="Who is importing?"
          />
          <div className={field()}>
            <label htmlFor={id}>IMDb CSV file</label>
            <Input type="file" id={id} name="file" accept=".csv,text/csv" />
            <span className={fieldHint}>Up to 500 titles and 1 MB.</span>
          </div>
          <div className={field()}>
            <label htmlFor={id + "-csv"}>Or paste CSV</label>
            <Textarea
              id={id + "-csv"}
              name="csv"
              maxLength={1048576}
              className="max-h-40"
              placeholder="Const,Title,Title Type"
            />
          </div>
          <Button type="submit" size="key">
            Preview import
          </Button>
        </fieldset>
      </div>
      <p role="status" className="font-medium">
        {stage.kind === "checking"
          ? "Matching titles on TMDB…"
          : stage.kind === "adding"
            ? "Adding plans…"
            : stage.kind === "added"
              ? `Added ${stage.report.added} to ${owner?.name}’s watchlist.`
              : stage.kind === "preview"
                ? `${ready} of ${stage.report.rows.length} ready for ${owner?.name}`
                : stage.kind === "error"
                  ? stage.message
                  : ""}
      </p>
      {report === undefined ? null : (
        <>
          {stage.kind === "added" ? (
            <Button size="key" type="button" onClick={done}>
              Done
            </Button>
          ) : (
            <div className="grid gap-3">
              <p className={fieldHint}>
                Existing plans and watched titles stay unchanged. New plans can
                sync to Trakt if connected.
              </p>
              <div className="flex flex-wrap gap-2">
                {ready > 0 ? (
                  <Button
                    size="key"
                    type="submit"
                    disabled={stage.kind === "adding"}
                  >
                    Import {ready} {ready === 1 ? "title" : "titles"}
                  </Button>
                ) : null}
                <Button
                  size="key"
                  variant="outline"
                  type="button"
                  disabled={stage.kind === "adding"}
                  onClick={() => setStage({ kind: "input" })}
                >
                  Back
                </Button>
              </div>
            </div>
          )}
          <ol aria-label="IMDb titles" className="grid min-w-0 gap-2">
            {report.rows.map((row, index) => (
              <li
                key={`${row.imdb_id}:${index}`}
                className="flex flex-wrap items-center justify-between gap-2 rounded-tile bg-wash p-3"
              >
                <div className="grid min-w-0 gap-1">
                  <span className="font-medium wrap-anywhere">
                    {row.title || "Untitled"}
                  </span>
                  <span className={fieldHint}>
                    {row.kind === "movie"
                      ? "Movie"
                      : row.kind === "series"
                        ? "Series"
                        : "Other"}{" "}
                    · {row.imdb_id}
                  </span>
                </div>
                <span
                  className={row.state === "ready" ? "text-sun" : fieldHint}
                >
                  {labels[row.state]}
                </span>
              </li>
            ))}
          </ol>
        </>
      )}
    </form>
  )
}

async function readCsv(form: HTMLFormElement): Promise<string | undefined> {
  const pasted = form.querySelector("textarea")?.value ?? ""
  const file = new FormData(form).get("file")

  if (file instanceof File && file.size > 0) {
    if (file.size > 1048576 || pasted.trim() !== "") return

    return file.text()
  }

  if (new TextEncoder().encode(pasted).length <= 1048576) return pasted
}
