import { z } from "zod"
import { useId, useState } from "react"
import { Segments, type ListSave } from "@/components/list-parts"
import {
  field,
  fieldHint,
  sheetActions,
  sheetBody,
} from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select"
import {
  format,
  formats,
  nameOf,
  status,
  statuses,
  syncProvider,
  unit,
  type Entry,
  type ReadingCommand,
  type ReadingList,
} from "@/lib/reading"
import { createRequestId } from "@/lib/request-id"

function ComicFields(): React.JSX.Element {
  const id = useId()

  return (
    <div className="grid grid-cols-2 gap-3">
      <div className={field()}>
        <label htmlFor={id + "year"}>Series year</label>
        <Input
          id={id + "year"}
          name="year"
          type="number"
          inputMode="numeric"
          min={1}
          max={9999}
          required
        />
      </div>
      <div className={field()}>
        <label htmlFor={id + "issue"}>Issue number</label>
        <Input
          id={id + "issue"}
          name="issue"
          maxLength={80}
          placeholder="40.1 or Annual"
          required
          pattern=".*\S.*"
        />
      </div>
    </div>
  )
}

export const steps = status.options.map((value) => ({
  value,
  label: statuses[value],
}))

export function ReadingEditor({
  item,
  list,
  busy,
  save,
  done,
}: Pick<ListSave<ReadingCommand>, "busy" | "save"> & {
  item: Entry | undefined
  list: ReadingList | undefined
  done: () => void
}): React.JSX.Element {
  const id = useId()
  const [requestId] = useState(createRequestId)
  const [title, setTitle] = useState(item?.title ?? "")
  const [kind, setKind] = useState<Entry["format"]>(item?.format ?? "book")
  const [measure, setMeasure] = useState<Entry["unit"]>(item?.unit ?? "page")

  const [stage, setStage] = useState<Entry["status"]>(
    item?.status ?? "planning"
  )

  const [total, setTotal] = useState(String(item?.total ?? ""))
  const [progress, setProgress] = useState(String(item?.progress ?? 0))
  const provider = syncProvider(item)
  const hardcover = provider === "hardcover"
  const linked = provider !== undefined
  const limit = total === "" ? null : Number(total)

  const full = stage === "complete" && limit !== null
  const singleIssue = measure === "issue" && limit === 1

  const current = full
    ? limit
    : stage === "planning" || singleIssue
      ? 0
      : Number(progress)

  function submit(event: React.SubmitEvent<HTMLFormElement>): void {
    event.preventDefault()
    const fields = new FormData(event.currentTarget)
    const position = { status: stage, progress: current, total: limit }

    const command: ReadingCommand =
      item === undefined
        ? {
            action: "add",
            request_id: requestId,
            title: title.trim(),
            format: kind,
            unit: measure,
            year: kind === "comic" ? Number(fields.get("year")) : null,
            issue:
              kind === "comic"
                ? z.string().parse(fields.get("issue")).trim()
                : null,
            list_id: list?.id,
            ...position,
          }
        : {
            action: "update",
            id: item.id,
            revision: item.revision,
            ...position,
          }

    void save(
      command,
      item === undefined ? "Title added" : "Progress updated"
    ).then((saved) => {
      if (saved) done()
    })
  }

  return (
    <form className={sheetBody({ gap: "form" })} onSubmit={submit}>
      {item === undefined ? (
        <>
          <div className={field()}>
            <label htmlFor={id + "format"}>Format</label>
            <NativeSelect
              id={id + "format"}
              size="field"
              value={kind}
              onChange={(event) => {
                const next = format.parse(event.target.value)
                setKind(next)
                setMeasure(
                  next === "comic"
                    ? "issue"
                    : next === "manga"
                      ? "chapter"
                      : next === "light_novel"
                        ? "volume"
                        : "page"
                )
                setTotal(next === "comic" ? "1" : "")
                setProgress("0")
              }}
            >
              {format.options.map((value) => (
                <NativeSelectOption key={value} value={value}>
                  {formats[value]}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </div>
          <div className={field({ emphasis: "title" })}>
            <label htmlFor={id + "title"}>
              {kind === "comic" ? "Series" : "Title"}
            </label>
            <Input
              id={id + "title"}
              required
              maxLength={500}
              pattern=".*\S.*"
              value={title}
              onChange={(event) => setTitle(event.target.value)}
            />
          </div>
          {kind === "comic" ? <ComicFields /> : null}
          <div className={field()}>
            <label htmlFor={id + "unit"}>Track by</label>
            <NativeSelect
              id={id + "unit"}
              size="field"
              value={measure}
              onChange={(event) => {
                const next = unit.parse(event.target.value)
                setMeasure(next)
                setTotal(next === "issue" ? "1" : "")
                setProgress("0")
              }}
            >
              {unit.options.map((value) =>
                value === "issue" && kind !== "comic" ? null : (
                  <NativeSelectOption key={value} value={value}>
                    {value[0]?.toUpperCase() + value.slice(1)}
                  </NativeSelectOption>
                )
              )}
            </NativeSelect>
          </div>
        </>
      ) : (
        <p className="text-lead leading-tight font-medium tracking-title wrap-anywhere">
          {nameOf(item)}
        </p>
      )}
      <Segments
        label="Reading status"
        options={steps}
        value={stage}
        choose={setStage}
      />
      {singleIssue ? null : (
        <div className="grid grid-cols-2 gap-3">
          <div className={field()}>
            <label htmlFor={id + "progress"}>
              {measure[0]?.toUpperCase() + measure.slice(1)}s read
            </label>
            <Input
              id={id + "progress"}
              type="number"
              inputMode="numeric"
              min={0}
              required
              disabled={stage === "planning" || full}
              max={
                limit === null
                  ? undefined
                  : hardcover && stage === "reading"
                    ? limit - 1
                    : limit
              }
              value={stage === "planning" || full ? String(current) : progress}
              onChange={(event) => setProgress(event.target.value)}
            />
          </div>
          <div className={field()}>
            <label htmlFor={id + "total"}>Total {measure}s</label>
            <Input
              id={id + "total"}
              type="number"
              inputMode="numeric"
              min={1}
              placeholder="Unknown"
              readOnly={linked}
              value={total}
              onChange={(event) => setTotal(event.target.value)}
            />
          </div>
        </div>
      )}
      {linked ? (
        <p className={fieldHint}>
          With sync on, changes also update this{" "}
          {provider === "anilist" ? "series on AniList" : "book on Hardcover"}.
        </p>
      ) : null}
      {item === undefined && list !== undefined ? (
        <p className={fieldHint}>Add to the end of {list.name}.</p>
      ) : null}
      <div className={sheetActions({ placement: "submit" })}>
        <Button type="submit" size="plate" disabled={busy}>
          {item === undefined ? "Add title" : "Save progress"}
        </Button>
      </div>
    </form>
  )
}
