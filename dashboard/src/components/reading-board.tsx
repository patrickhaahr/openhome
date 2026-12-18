import { useEffect, useState } from "react"
import { BookOpenTextIcon } from "@phosphor-icons/react/dist/csr/BookOpenText"
import { BookmarkSimpleIcon } from "@phosphor-icons/react/dist/csr/BookmarkSimple"
import { CheckIcon } from "@phosphor-icons/react/dist/csr/Check"
import { ListNumbersIcon } from "@phosphor-icons/react/dist/csr/ListNumbers"
import { PlugsIcon } from "@phosphor-icons/react/dist/csr/Plugs"
import { PlusIcon } from "@phosphor-icons/react/dist/csr/Plus"
import { OpenConnection } from "@/components/control-alert"
import { useIdleBlock } from "@/components/idle-block"
import {
  ListBar,
  ListBarEnd,
  ListEmpty,
  ListsFrame,
  listKey,
  listKeys,
} from "@/components/list-frame"
import {
  FeedbackLine,
  ListSheet,
  PersonKeys,
  useListSave,
} from "@/components/list-parts"
import { ReadingTile } from "@/components/reading-tile"
import { ReadingChapters } from "@/components/reading-chapters"
import { ReadingCatalog } from "@/components/reading-catalog"
import {
  ReadingDetails,
  EditMetadata,
  ReadingCover,
} from "@/components/reading-details"
import { ReadingEditor } from "@/components/reading-editor"
import { NewReadingList, ReadingOrder } from "@/components/reading-order"
import { ReadingServices } from "@/components/reading-services"
import { Button } from "@/components/ui/button"
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select"
import type { WishSearch } from "@/lib/lists"
import {
  count,
  format,
  formats,
  nameOf,
  readingFailure,
  status,
  statuses,
  type Entry,
  type Lookup,
  type CatalogQuery,
  type ReadingCommand,
  type ReadingReceipt,
  type ReadingState,
} from "@/lib/reading"

type Panel =
  | { kind: "create" | "order" | "services" | "add" }
  | { kind: "edit" | "detail" | "metadata" | "link"; item: Entry }
  | { kind: "manual" }

const titles = {
  create: "New reading list",
  order: "Edit reading order",
  add: "Add a title",
  manual: "Enter a title",
  detail: "Title details",
  metadata: "Edit details",
  link: "Find a match",
  edit: "Update progress",
  services: "Reading services",
}

export function ReadingBoard({
  data,
  lead,
  search,
  choose,
  change,
  find,
  refresh,
}: {
  data: ReadingState
  lead: React.ReactNode
  search: WishSearch
  choose: (search: WishSearch) => void
  change: (owner: string, command: ReadingCommand) => Promise<ReadingReceipt>
  find: (owner: string, q: CatalogQuery) => ReturnType<Lookup>
  refresh: () => Promise<void>
}): React.JSX.Element {
  const owner = data.state === "available" ? data.owner : undefined
  const [panel, setPanel] = useState<Panel>()
  const [stage, setStage] = useState("")
  const [kind, setKind] = useState("")
  const [receipt, setReceipt] = useState("")

  const { busy, feedback, save } = useListSave<
    ReadingCommand,
    keyof typeof readingFailure
  >(
    async (command) => {
      if (owner === undefined) return { state: "failed", reason: "not-found" }
      setReceipt("")
      const result = await change(owner.id, command)

      if (result.state === "saved") {
        if (result.created !== undefined)
          choose({ person: owner.id, list: result.created })

        if (result.imported !== undefined)
          setReceipt(
            `${result.imported.added} added · ${result.imported.skipped} skipped`
          )
      }

      return result
    },
    refresh,
    readingFailure,
    "unreachable"
  )

  useIdleBlock(busy)

  const live =
    data.state === "available" &&
    data.connections?.some(
      (service) =>
        service.state === "connected" ||
        service.state === "retrying" ||
        service.state === "conflict" ||
        (service.state === "available" &&
          data.entries.some((item) => item.metadata == null))
    ) === true

  useEffect(() => {
    if (!live || busy || (panel !== undefined && panel.kind !== "services"))
      return

    const timer = setInterval(() => {
      if (document.visibilityState === "visible")
        void refresh().catch(() => undefined)
    }, 15000)

    return () => clearInterval(timer)
  }, [live, busy, panel, refresh])

  if (data.state === "unavailable" || owner === undefined)
    return (
      <ListsFrame>
        <ListBar>{lead}</ListBar>
        {data.state === "unavailable" ? (
          <ListEmpty icon={BookOpenTextIcon} title="Library unavailable">
            <p>{readingFailure[data.reason]}</p>
            <OpenConnection />
          </ListEmpty>
        ) : (
          <ListEmpty icon={BookOpenTextIcon} title="No readers yet">
            <p>Add household members under Wish.</p>
          </ListEmpty>
        )}
      </ListsFrame>
    )

  const { entries, lists, connections } = data
  const byId = new Map(entries.map((item) => [item.id, item]))
  const list = lists.find((item) => item.id === search.list)

  const ordered =
    list === undefined
      ? entries
      : list.entry_ids.flatMap((id) => byId.get(id) ?? [])

  const next =
    list === undefined
      ? entries.find((item) => item.status === "reading")
      : byId.get(list.next_id ?? "")

  const complete = ordered.filter((item) => item.status === "complete").length

  const visible = ordered.flatMap((item, index) =>
    (stage === "" || item.status === stage) &&
    (kind === "" || item.format === kind)
      ? [{ item, index }]
      : []
  )

  const conflict =
    connections?.some((service) => service.conflicts.length > 0) === true

  function close(): void {
    setPanel(undefined)
    setReceipt("")
  }

  function markRead(item: Entry): void {
    void save(
      {
        action: "update",
        id: item.id,
        revision: item.revision,
        status: "complete",
        progress: item.total ?? item.progress,
        total: item.total,
      },
      `${nameOf(item)} marked read`
    )
  }

  return (
    <ListsFrame aria-busy={busy}>
      <ListBar>
        {lead}
        <PersonKeys
          owners={data.owners}
          selected={owner.id}
          everyone={false}
          choose={(person) => choose({ person, list: undefined })}
        />
        <ListBarEnd>
          <Button
            size="key"
            variant="outline"
            onClick={() => setPanel({ kind: "services" })}
          >
            <PlugsIcon aria-hidden="true" />
            {conflict ? "Review sync" : "Services"}
          </Button>
          <Button size="key" onClick={() => setPanel({ kind: "add" })}>
            <PlusIcon aria-hidden="true" weight="bold" />
            Add a title
          </Button>
        </ListBarEnd>
      </ListBar>
      <div role="group" aria-label="Reading lists" className={listKeys}>
        <button
          type="button"
          className={listKey()}
          aria-pressed={list === undefined}
          onClick={() => choose({ person: owner.id, list: undefined })}
        >
          Library
        </button>
        {lists.map((item) => (
          <button
            type="button"
            key={item.id}
            className={listKey()}
            aria-pressed={list?.id === item.id}
            onClick={() => choose({ person: owner.id, list: item.id })}
          >
            <span className="wrap-anywhere">{item.name}</span>
          </button>
        ))}
        <button
          type="button"
          className={listKey({
            kind: "new",
            className: lists.length
              ? "max-sm:size-11 max-sm:justify-center max-sm:px-0"
              : undefined,
          })}
          onClick={() => setPanel({ kind: "create" })}
        >
          <PlusIcon aria-hidden="true" weight="bold" />
          <span className={lists.length ? "max-sm:sr-only" : undefined}>
            New list
          </span>
        </button>
      </div>
      {panel === undefined ? (
        <FeedbackLine feedback={feedback} busy={busy} />
      ) : null}
      <div className="grid items-start gap-board lg:grid-cols-5">
        <section
          className="grid min-w-0 content-start gap-5 rounded-sheet bg-tile p-callout max-sm:gap-3 max-sm:p-5 lg:col-span-2"
          aria-label={list?.name ?? "Library overview"}
        >
          <div className="flex items-center justify-between gap-2">
            <h2 className="font-medium wrap-anywhere">
              {list?.name ?? `${owner.name}’s library`}
            </h2>
            <BookOpenTextIcon
              aria-hidden="true"
              size={32}
              weight="light"
              className="shrink-0"
            />
          </div>
          {ordered.length === 0 ? (
            <p className="text-muted-ink">
              {list === undefined
                ? "Add a title or import your library from Services."
                : "Add a title or choose existing titles in Edit order."}
            </p>
          ) : (
            <>
              <div className="flex items-center gap-4">
                {next === undefined ? null : (
                  <button
                    type="button"
                    className="w-24 shrink-0 rounded-poster max-sm:w-18"
                    aria-label={`View next title, ${nameOf(next)}`}
                    onClick={() => setPanel({ kind: "detail", item: next })}
                  >
                    <ReadingCover
                      title={nameOf(next)}
                      url={next.metadata?.cover_url}
                    />
                  </button>
                )}
                <div className="grid min-w-0 gap-2">
                  <p className="flex items-center gap-1.5 text-small font-semibold text-muted-ink">
                    <BookmarkSimpleIcon
                      className="text-sun"
                      weight="fill"
                      aria-hidden="true"
                    />
                    {next === undefined
                      ? complete === ordered.length
                        ? "All read"
                        : "Planning"
                      : list === undefined
                        ? "Continue reading"
                        : "Next up"}
                  </p>
                  <p
                    data-slot="reading-next"
                    className="text-lead leading-none font-medium tracking-headline wrap-anywhere"
                  >
                    {next !== undefined
                      ? nameOf(next)
                      : complete === ordered.length
                        ? `${complete} of ${ordered.length} read`
                        : "Choose a title to start"}
                  </p>
                  {next !== undefined && next.unit !== "issue" ? (
                    <p className="text-muted-ink tabular-nums">{count(next)}</p>
                  ) : null}
                </div>
              </div>
              {next === undefined ? null : (
                <div className="flex flex-wrap gap-2">
                  <Button
                    size="key"
                    disabled={busy}
                    onClick={() =>
                      next.unit === "issue"
                        ? markRead(next)
                        : setPanel({ kind: "edit", item: next })
                    }
                  >
                    {next.unit === "issue" ? (
                      <>
                        <CheckIcon aria-hidden="true" />
                        Mark read
                      </>
                    ) : (
                      "Update progress"
                    )}
                  </Button>
                </div>
              )}
              <div className="grid gap-2">
                <div
                  aria-hidden="true"
                  className="h-1.5 overflow-hidden rounded-full bg-wash-strong"
                >
                  <div
                    className="h-full w-(--share) rounded-full bg-sun"
                    style={{
                      "--share": `${(100 * complete) / ordered.length}%`,
                    }}
                  />
                </div>
                <p className="text-small text-muted-ink tabular-nums">
                  {complete} of {ordered.length} complete
                </p>
              </div>
            </>
          )}
        </section>
        <section
          className="grid min-w-0 gap-4 lg:col-span-3"
          aria-label="Titles"
        >
          <div className="flex flex-wrap items-center gap-2">
            <NativeSelect
              aria-label="Filter by status"
              value={stage}
              onChange={(event) => setStage(event.target.value)}
            >
              <NativeSelectOption value="">All statuses</NativeSelectOption>
              {status.options.map((value) => (
                <NativeSelectOption key={value} value={value}>
                  {statuses[value]}
                </NativeSelectOption>
              ))}
            </NativeSelect>
            <NativeSelect
              aria-label="Filter by format"
              value={kind}
              onChange={(event) => setKind(event.target.value)}
            >
              <NativeSelectOption value="">All formats</NativeSelectOption>
              {format.options.map((value) => (
                <NativeSelectOption key={value} value={value}>
                  {formats[value]}
                </NativeSelectOption>
              ))}
            </NativeSelect>
            {list === undefined ? null : (
              <div className="ms-auto">
                <Button
                  variant="outline"
                  onClick={() => setPanel({ kind: "order" })}
                >
                  <ListNumbersIcon aria-hidden="true" />
                  <span className="max-sm:sr-only">Edit order</span>
                </Button>
              </div>
            )}
          </div>
          {visible.length === 0 ? (
            <p className="text-muted-ink">
              {ordered.length === 0
                ? "No titles yet."
                : "No titles match these filters."}
            </p>
          ) : (
            <ol className="grid grid-cols-lists-fill-38 items-start gap-x-4 gap-y-6 max-sm:grid-cols-2 max-sm:gap-x-3">
              {visible.map(({ item, index }) => (
                <ReadingTile
                  key={item.id}
                  item={item}
                  number={list === undefined ? undefined : index + 1}
                  busy={busy}
                  markRead={markRead}
                  edit={() => setPanel({ kind: "edit", item })}
                  detail={() => setPanel({ kind: "detail", item })}
                />
              ))}
            </ol>
          )}
        </section>
      </div>
      <ListSheet
        open={panel !== undefined}
        close={() => {
          if (!busy) close()
        }}
        title={panel === undefined ? "Reading" : titles[panel.kind]}
      >
        {panel === undefined ? null : (
          <>
            <p className="font-medium wrap-anywhere text-muted-ink">
              {owner.name}
            </p>
            <FeedbackLine feedback={feedback} busy={busy} />
            {panel.kind === "add" || panel.kind === "link" ? (
              <ReadingCatalog
                lookup={(query) => find(owner.id, query)}
                connections={connections}
                entry={panel.kind === "link" ? panel.item : undefined}
                list={list}
                busy={busy}
                save={save}
                done={close}
                manual={() => setPanel({ kind: "manual" })}
              />
            ) : null}
            {panel.kind === "detail" ? (
              <ReadingDetails item={panel.item}>
                <p className="text-muted-ink">
                  {statuses[panel.item.status]}
                  {panel.item.unit === "issue"
                    ? null
                    : ` · ${count(panel.item)}`}
                </p>
                {panel.item.format !== "comic" ||
                panel.item.unit === "chapter" ? (
                  <ReadingChapters
                    key={owner.id + panel.item.id}
                    owner={owner.id}
                    id={panel.item.id}
                  />
                ) : null}
                <div className="flex flex-wrap gap-2">
                  <Button
                    onClick={() => setPanel({ kind: "edit", item: panel.item })}
                  >
                    Update progress
                  </Button>
                  <Button
                    variant="outline"
                    onClick={() =>
                      setPanel({ kind: "metadata", item: panel.item })
                    }
                  >
                    Edit details
                  </Button>
                  <Button
                    variant="outline"
                    onClick={() => setPanel({ kind: "link", item: panel.item })}
                  >
                    Find a match
                  </Button>
                </div>
              </ReadingDetails>
            ) : null}
            {panel.kind === "metadata" ? (
              <EditMetadata
                busy={busy}
                save={save}
                done={close}
                item={panel.item}
              />
            ) : null}
            {panel.kind === "manual" || panel.kind === "edit" ? (
              <ReadingEditor
                item={panel.kind === "edit" ? panel.item : undefined}
                list={list}
                busy={busy}
                save={save}
                done={close}
              />
            ) : null}
            {panel.kind === "create" ? (
              <NewReadingList busy={busy} save={save} done={close} />
            ) : null}
            {panel.kind === "order" && list !== undefined ? (
              <ReadingOrder
                entries={byId}
                list={list}
                busy={busy}
                save={save}
                done={close}
              />
            ) : null}
            {panel.kind === "services" ? (
              <ReadingServices
                connections={connections}
                owner={owner.id}
                busy={busy}
                save={save}
                receipt={receipt}
              />
            ) : null}
          </>
        )}
      </ListSheet>
    </ListsFrame>
  )
}
