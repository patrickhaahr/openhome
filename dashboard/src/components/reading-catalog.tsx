import { useId, useState } from "react"
import { ArrowLeftIcon } from "@phosphor-icons/react/dist/csr/ArrowLeft"
import { MagnifyingGlassIcon } from "@phosphor-icons/react/dist/csr/MagnifyingGlass"
import { Segments, type ListSave } from "@/components/list-parts"
import { ReadingCover, ReadingDetails } from "@/components/reading-details"
import { steps } from "@/components/reading-editor"
import { field, fieldHint, sheetActions } from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select"
import {
  catalog,
  formats,
  nameOf,
  sources,
  type Candidate,
  type Connection,
  type Entry,
  type Lookup,
  type ReadingCommand,
  type ReadingList,
} from "@/lib/reading"
import { createRequestId } from "@/lib/request-id"

type Props = Pick<ListSave<ReadingCommand>, "busy" | "save"> & {
  entry: Entry | undefined
  list: ReadingList | undefined
  done: () => void
}

function Apply({
  result,
  entry,
  list,
  busy,
  save,
  done,
}: Props & { result: Candidate }): React.JSX.Element {
  const [requestId] = useState(createRequestId)
  const [stage, setStage] = useState<Entry["status"]>("planning")
  const [progress, setProgress] = useState("0")
  const id = useId()

  const total =
    result.unit === "page"
      ? result.pages
      : result.unit === "chapter"
        ? result.chapters
        : result.unit === "issue"
          ? 1
          : result.volumes

  const label =
    entry === undefined
      ? list === undefined
        ? "Add to library"
        : "Add to list"
      : "Use these details"

  function submit(event: React.SubmitEvent<HTMLFormElement>): void {
    event.preventDefault()
    const { provider, external_id, edition_id } = result

    const target =
      entry === undefined
        ? {
            status: stage,
            progress:
              stage === "complete"
                ? (total ?? Number(progress))
                : stage === "planning"
                  ? 0
                  : Number(progress),
            list_id: list?.id,
          }
        : { entry_id: entry.id, revision: entry.revision }

    void save(
      {
        action: "apply",
        request_id: requestId,
        provider,
        external_id,
        edition_id,
        ...target,
      },
      entry === undefined ? "Title added" : "Details linked"
    ).then((saved) => {
      if (saved) done()
    })
  }

  return (
    <form className="grid gap-4" onSubmit={submit}>
      <ReadingDetails item={result}>
        {entry === undefined ? (
          <>
            <Segments
              fit
              label="Reading status"
              options={steps}
              value={stage}
              choose={setStage}
            />
            {stage !== "reading" || result.unit === "issue" ? null : (
              <div className={field()}>
                <label htmlFor={id}>
                  {result.unit[0]?.toUpperCase() + result.unit.slice(1)}s read
                </label>
                <Input
                  id={id}
                  type="number"
                  min={0}
                  required
                  max={
                    result.provider === "hardcover" && total !== undefined
                      ? total - 1
                      : total
                  }
                  value={progress}
                  onChange={(event) => setProgress(event.target.value)}
                />
              </div>
            )}
            {list === undefined ? null : (
              <p className={fieldHint}>Add to the end of {list.name}.</p>
            )}
          </>
        ) : (
          <p className={fieldHint}>
            Link to {nameOf(entry)} and keep your progress.
          </p>
        )}
        {result.provider === "metron" ? null : (
          <p className={fieldHint}>
            With sync enabled, this selection allows OpenHome to share progress
            and completion with {sources[result.provider]}.
          </p>
        )}
      </ReadingDetails>
      <div className={sheetActions({ placement: "submit" })}>
        <Button type="submit" size="plate" disabled={busy}>
          {label}
        </Button>
      </div>
    </form>
  )
}

type Results =
  | { kind: "idle" | "searching" | "unavailable" }
  | { kind: "found"; items: Candidate[]; error?: boolean }
  | { kind: "loading"; items: Candidate[] }
  | { kind: "detail"; items: Candidate[]; result: Candidate }

const labels = {
  hardcover: "Hardcover · Books and novels",
  metron: "Metron · Comic issues",
  anilist: "AniList · Manga and light novels",
}

function focusResult(element: HTMLButtonElement | null): void {
  element?.focus()
}

export function ReadingCatalog({
  lookup,
  connections,
  manual,
  ...props
}: Props & {
  lookup: Lookup
  connections: Connection[] | null
  manual: () => void
}): React.JSX.Element {
  const id = useId()

  const available = catalog.options.filter(
    (provider) =>
      connections?.some(
        (item) =>
          item.provider === provider &&
          ["available", "connected", "retrying", "conflict"].includes(
            item.state
          )
      ) === true
  )

  const { entry } = props

  const preferred =
    entry?.format === "comic"
      ? "metron"
      : entry?.format === "manga" || entry?.format === "light_novel"
        ? "anilist"
        : "hardcover"

  const [provider, setProvider] = useState<Candidate["provider"]>(
    available.includes(preferred) ? preferred : (available[0] ?? preferred)
  )

  const [query, setQuery] = useState(entry === undefined ? "" : nameOf(entry))
  const [results, setResults] = useState<Results>({ kind: "idle" })
  const loading = results.kind === "searching" || results.kind === "loading"

  async function search(): Promise<void> {
    setResults({ kind: "searching" })
    const items = await lookup({ provider, q: query.trim() }).catch(() => null)
    setResults(
      items === null ? { kind: "unavailable" } : { kind: "found", items }
    )
  }

  async function pick(
    { provider, external_id, edition_id }: Candidate,
    items: Candidate[]
  ): Promise<void> {
    setResults({ kind: "loading", items })

    const [result] =
      (await lookup({ provider, external_id, edition_id }).catch(() => null)) ??
      []

    setResults(
      result === undefined
        ? { kind: "found", items, error: true }
        : { kind: "detail", items, result }
    )
  }

  if (results.kind === "detail")
    return (
      <>
        <div>
          <Button
            variant="outline"
            ref={focusResult}
            disabled={props.busy}
            onClick={() => setResults({ kind: "found", items: results.items })}
          >
            <ArrowLeftIcon aria-hidden="true" />
            Back to results
          </Button>
        </div>
        <Apply {...props} result={results.result} />
      </>
    )

  return (
    <>
      {available.length === 0 ? (
        <p>Set up a catalog under Services to search for titles.</p>
      ) : (
        <form
          className="grid gap-3"
          onSubmit={(event) => {
            event.preventDefault()
            void search()
          }}
        >
          <div className={field()}>
            <label htmlFor={id + "provider"}>Catalog</label>
            <NativeSelect
              id={id + "provider"}
              size="field"
              disabled={loading}
              value={provider}
              onChange={(event) => {
                setProvider(catalog.parse(event.target.value))
                setResults({ kind: "idle" })
              }}
            >
              {catalog.options.map((value) => (
                <NativeSelectOption
                  key={value}
                  value={value}
                  disabled={!available.includes(value)}
                >
                  {labels[value]}
                  {available.includes(value) ? "" : " · Unavailable"}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </div>
          <div className={field()}>
            <label htmlFor={id + "query"}>
              {provider === "metron"
                ? "Series and issue"
                : provider === "hardcover"
                  ? "Title or ISBN"
                  : "Title"}
            </label>
            <Input
              required
              maxLength={500}
              pattern=".*\S.*"
              type="search"
              disabled={loading}
              id={id + "query"}
              value={query}
              placeholder={
                provider === "metron"
                  ? "Avengers (2012) #40"
                  : `Search ${sources[provider]}`
              }
              onChange={(event) => {
                setQuery(event.target.value)
                setResults({ kind: "idle" })
              }}
            />
          </div>
          <Button
            type="submit"
            size="plate"
            disabled={loading || query.trim() === ""}
          >
            <MagnifyingGlassIcon aria-hidden="true" /> Search{" "}
            {sources[provider]}
          </Button>
        </form>
      )}
      {entry === undefined ? (
        <Button variant="outline" onClick={manual}>
          Enter manually
        </Button>
      ) : null}
      <p role="status" className="text-muted-ink empty:hidden">
        {results.kind === "searching"
          ? "Searching…"
          : results.kind === "loading"
            ? "Loading details…"
            : results.kind === "unavailable"
              ? "Catalog unavailable. Check Services or try again."
              : results.kind === "found"
                ? results.error === true
                  ? "Could not load these details. Try another result."
                  : results.items.length === 0
                    ? "No matches. Try a different title."
                    : "Select a match to review its details."
                : ""}
      </p>
      {results.kind === "found" || results.kind === "loading" ? (
        <ul className="grid gap-2" aria-label="Catalog results">
          {results.items.map((item) => (
            <li key={item.external_id + ":" + String(item.edition_id)}>
              <button
                type="button"
                className="flex w-full items-center gap-4 rounded-plate p-2 text-start hover:bg-wash"
                disabled={loading}
                onClick={() => void pick(item, results.items)}
              >
                <span className="w-16 shrink-0">
                  <ReadingCover title={item.title} url={item.cover_url} />
                </span>
                <span className="grid min-w-0 gap-1 wrap-anywhere">
                  <span className="text-large leading-tight font-medium">
                    {nameOf(item)}
                  </span>
                  <span className={fieldHint}>
                    {[
                      formats[item.format],
                      item.authors?.join(", "),
                      item.release_date,
                      item.edition,
                      item.publisher,
                      item.pages === undefined
                        ? undefined
                        : `${item.pages} pages`,
                      item.isbn,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                  <span className="text-label text-muted-ink">
                    {sources[item.provider]} #{item.external_id}
                    {item.edition_id === undefined
                      ? null
                      : ` · Edition #${item.edition_id}`}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </>
  )
}
