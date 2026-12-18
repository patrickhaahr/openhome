import { useId, useState } from "react"
import { ArrowDownIcon } from "@phosphor-icons/react/dist/csr/ArrowDown"
import { ArrowUpIcon } from "@phosphor-icons/react/dist/csr/ArrowUp"
import { MinusIcon } from "@phosphor-icons/react/dist/csr/Minus"
import { PlusIcon } from "@phosphor-icons/react/dist/csr/Plus"
import type { ListSave } from "@/components/list-parts"
import {
  field,
  fieldHint,
  sheetActions,
  sheetBody,
} from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  nameOf,
  type Entry,
  type ReadingCommand,
  type ReadingList,
} from "@/lib/reading"
import { createRequestId } from "@/lib/request-id"

type Props = Pick<ListSave<ReadingCommand>, "busy" | "save"> & {
  done: () => void
}

export function NewReadingList({ busy, save, done }: Props): React.JSX.Element {
  const [requestId] = useState(createRequestId)
  const id = useId()
  const [name, setName] = useState("")

  return (
    <form
      className={sheetBody()}
      onSubmit={(event) => {
        event.preventDefault()
        void save(
          { action: "create", name: name.trim(), request_id: requestId },
          "List created"
        ).then((saved) => {
          if (saved) done()
        })
      }}
    >
      <div className={field({ emphasis: "title" })}>
        <label htmlFor={id}>List name</label>
        <Input
          id={id}
          required
          pattern=".*\S.*"
          maxLength={500}
          placeholder="Road to Secret Wars"
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
      </div>
      <p className={fieldHint}>
        Mix series and formats in any order. Each title keeps its progress
        across lists.
      </p>
      <Button size="plate" type="submit" disabled={busy}>
        Create list
      </Button>
    </form>
  )
}

export function ReadingOrder({
  entries,
  list,
  busy,
  save,
  done,
}: Props & {
  entries: Map<string, Entry>
  list: ReadingList
}): React.JSX.Element {
  const [original] = useState(list)
  const [ids, setIds] = useState(original.entry_ids)
  const [query, setQuery] = useState("")
  const members = new Set(ids)

  const matches = Array.from(entries.values()).filter(
    (item) =>
      !members.has(item.id) &&
      nameOf(item).toLowerCase().includes(query.trim().toLowerCase())
  )

  function move(index: number, to: number): void {
    const next = [...ids]
    const [item] = next.splice(index, 1)

    if (item === undefined) return
    next.splice(to, 0, item)
    setIds(next)
  }

  return (
    <div className={sheetBody()}>
      <p className="wrap-anywhere text-muted-ink">{original.name}</p>
      <ol className="grid gap-2" aria-label="Reading order">
        {ids.map((id, index) => {
          const item = entries.get(id)

          if (item === undefined) return null
          const title = nameOf(item)

          return (
            <li key={id} className="flex items-center gap-1">
              <span className="me-1 text-muted-ink tabular-nums">
                {index + 1}
              </span>
              <span className="min-w-0 flex-1 font-medium wrap-anywhere">
                {title}
              </span>
              <Button
                size="icon"
                variant="outline"
                aria-label={`Move ${title} up`}
                disabled={index === 0 || busy}
                onClick={() => move(index, index - 1)}
              >
                <ArrowUpIcon aria-hidden="true" />
              </Button>
              <Button
                size="icon"
                variant="outline"
                aria-label={`Move ${title} down`}
                disabled={index === ids.length - 1 || busy}
                onClick={() => move(index, index + 1)}
              >
                <ArrowDownIcon aria-hidden="true" />
              </Button>
              <Button
                size="icon"
                variant="ghost"
                aria-label={`Remove ${title} from list`}
                disabled={busy}
                onClick={() => setIds(ids.filter((entry) => entry !== id))}
              >
                <MinusIcon aria-hidden="true" />
              </Button>
            </li>
          )
        })}
      </ol>
      <p className={fieldHint}>
        Removing a title here keeps it in your library.
      </p>
      <h3 className="text-large font-medium">Add from library</h3>
      <Input
        aria-label="Search library"
        type="search"
        placeholder="Find a title"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      {matches.length === 0 ? (
        <p className={fieldHint}>No more matching titles.</p>
      ) : (
        <ul className="grid gap-2">
          {matches.map((item) => (
            <li key={item.id}>
              <button
                type="button"
                className="flex min-h-12 w-full items-center gap-3 rounded-plate bg-wash px-4 py-2 text-start hover:bg-wash-strong"
                disabled={busy}
                onClick={() => setIds([...ids, item.id])}
              >
                <PlusIcon className="shrink-0" aria-hidden="true" />
                <span className="wrap-anywhere">
                  <span className="sr-only">Add </span>
                  {nameOf(item)}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className={sheetActions({ placement: "submit" })}>
        <Button
          size="plate"
          disabled={busy}
          onClick={() => {
            void save(
              {
                action: "order",
                id: original.id,
                entry_ids: ids,
                expected_entry_ids: original.entry_ids,
              },
              "Reading order saved"
            ).then((saved) => {
              if (saved) done()
            })
          }}
        >
          Save order
        </Button>
      </div>
    </div>
  )
}
