import { z } from "zod"
import { useId, useState } from "react"
import { BookOpenTextIcon } from "@phosphor-icons/react/dist/csr/BookOpenText"
import { StarIcon } from "@phosphor-icons/react/dist/csr/Star"
import type { ListSave } from "@/components/list-parts"
import {
  field,
  fieldHint,
  sheetActions,
  sheetBody,
} from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Textarea } from "@/components/ui/textarea"
import {
  formats,
  nameOf,
  sources,
  trustedImage,
  type Entry,
  type Metadata,
  type ReadingCommand,
} from "@/lib/reading"

export function ReadingCover({
  title,
  url,
}: {
  title: string
  url: string | undefined
}): React.JSX.Element {
  return (
    <span
      aria-hidden="true"
      className="relative block aspect-2/3 overflow-hidden rounded-poster bg-wash-strong"
    >
      <span className="absolute inset-0 flex flex-col justify-between gap-3 p-3">
        <BookOpenTextIcon
          size={28}
          weight="light"
          className="shrink-0 text-muted-ink"
        />
        <span className="line-clamp-5 leading-compact font-semibold tracking-title text-balance wrap-anywhere">
          {title}
        </span>
      </span>
      {url === undefined ? null : (
        <img
          key={url}
          alt=""
          src={url}
          className="absolute inset-0 size-full object-cover transition-transform duration-mid ease-app group-hover/title:scale-103"
          loading="lazy"
          decoding="async"
          referrerPolicy="no-referrer"
          onError={(event) => {
            event.currentTarget.hidden = true
          }}
        />
      )}
    </span>
  )
}

export function ReadingDetails({
  item,
  children,
}: {
  item: Entry | Metadata
  children: React.ReactNode
}): React.JSX.Element {
  const title = nameOf(item)
  const data = "id" in item ? item.metadata : item
  const provider = data?.provider
  const authors = data?.authors?.join(", ")

  const facts = [
    ["Illustration", data?.artists?.join(", ")],
    ["Series", [data?.series, data?.series_order].filter(Boolean).join(" · ")],
    ["Edition", data?.edition],
    ["ISBN", data?.isbn],
    ["Publisher", data?.publisher],
    ["Released", data?.release_date],
    ["Publishing status", data?.publishing_status?.replaceAll("_", " ")],
    [
      "Length",
      [
        data?.pages === undefined ? undefined : `${data.pages} pages`,
        data?.chapters === undefined ? undefined : `${data.chapters} chapters`,
        data?.volumes === undefined ? undefined : `${data.volumes} volumes`,
      ]
        .filter(Boolean)
        .join(" · "),
    ],
    ["Genres", data?.genres?.join(", ")],
    ["Tags", data?.tags?.join(", ")],
    ["Characters", data?.characters?.join(", ")],
    ["Story arcs", data?.arcs?.join(", ")],
    ["Related works", data?.relations?.join(" · ")],
  ] as const

  return (
    <div className="grid min-w-0 gap-4 wrap-anywhere">
      {data?.banner_url === undefined ? null : (
        <img
          className="h-24 w-full rounded-plate object-cover"
          alt=""
          src={data.banner_url}
          referrerPolicy="no-referrer"
          onError={(event) => {
            event.currentTarget.hidden = true
          }}
        />
      )}
      <div className="grid grid-cols-lists-aside-36 items-start gap-5 max-sm:grid-cols-lists-aside-28">
        <ReadingCover title={title} url={data?.cover_url} />
        <div className="grid gap-2 self-center">
          <p className={fieldHint}>
            {formats[item.format]}
            {provider === undefined || provider === "manual"
              ? null
              : ` · ${sources[provider]}`}
          </p>
          <h3 className="text-lead leading-tight font-medium tracking-title">
            {title}
          </h3>
          {authors !== undefined && authors !== "" ? <p>{authors}</p> : null}
          {data?.score === undefined ? null : (
            <p className="flex items-center gap-1 text-small font-semibold tabular-nums">
              <StarIcon aria-hidden="true" weight="fill" className="text-sun" />
              <span className="sr-only">Rating </span>
              {data.score} / {provider === "anilist" ? 100 : 5}
            </p>
          )}
        </div>
      </div>
      {children}
      {data?.synopsis !== undefined && data.synopsis !== "" ? (
        <details className="rounded-plate bg-wash px-4">
          <summary className="cursor-pointer py-3 font-medium">
            Synopsis <span className={fieldHint}> · May contain spoilers</span>
          </summary>
          <p className="pb-4 leading-normal whitespace-pre-line">
            {data.synopsis}
          </p>
        </details>
      ) : null}
      <dl className="grid gap-3 empty:hidden">
        {facts.map(([label, value]) =>
          value !== undefined && value !== "" ? (
            <div key={label} className="grid gap-0.5">
              <dt className="text-label font-semibold text-muted-ink">
                {label}
              </dt>
              <dd>{value}</dd>
            </div>
          ) : null
        )}
      </dl>
    </div>
  )
}

export function EditMetadata({
  item,
  busy,
  save,
  done,
}: Pick<ListSave<ReadingCommand>, "busy" | "save"> & {
  item: Entry
  done: () => void
}): React.JSX.Element {
  const id = useId()
  const [error, setError] = useState(false)
  const { metadata, overrides } = item

  function submit(event: React.SubmitEvent<HTMLFormElement>): void {
    event.preventDefault()
    const fields = new FormData(event.currentTarget)

    const value = (key: string) =>
      z.string().parse(fields.get(key)).trim() || undefined

    const cover_url = value("cover_url")

    if (cover_url !== undefined && !trustedImage(cover_url)) {
      setError(true)

      return
    }

    setError(false)
    void save(
      {
        action: "metadata",
        id: item.id,
        revision: item.revision,
        overrides: {
          title: value("title"),
          authors: value("authors")
            ?.split("\n")
            .map((name) => name.trim())
            .filter(Boolean),
          publisher: value("publisher"),
          cover_url,
          synopsis: value("synopsis"),
        },
      },
      "Details updated"
    ).then((saved) => {
      if (saved) done()
    })
  }

  return (
    <form className={sheetBody({ gap: "form" })} onSubmit={submit}>
      <p className={fieldHint}>
        Changes stay in your library. Clear a field to use the original details.
      </p>
      <div className={field()}>
        <label htmlFor={id + "title"}>Display title</label>
        <Input
          name="title"
          id={id + "title"}
          defaultValue={overrides?.title}
          placeholder={item.title}
          maxLength={500}
        />
      </div>
      <div className={field()}>
        <label htmlFor={id + "authors"}>Authors, one per line</label>
        <Textarea
          name="authors"
          id={id + "authors"}
          defaultValue={overrides?.authors?.join("\n")}
          placeholder={metadata?.authors?.join("\n")}
        />
      </div>
      <div className={field()}>
        <label htmlFor={id + "publisher"}>Publisher</label>
        <Input
          name="publisher"
          id={id + "publisher"}
          defaultValue={overrides?.publisher}
          placeholder={metadata?.publisher}
        />
      </div>
      <div className={field()}>
        <label htmlFor={id + "cover"}>Cover URL</label>
        <Input
          type="url"
          name="cover_url"
          id={id + "cover"}
          defaultValue={overrides?.cover_url}
          aria-invalid={error}
          placeholder="https://"
        />
        <p className={fieldHint}>
          Use an HTTPS image from AniList, Metron or Hardcover.
        </p>
        {error ? (
          <p role="alert">This address is outside the supported image hosts.</p>
        ) : null}
      </div>
      <div className={field()}>
        <label htmlFor={id + "synopsis"}>Synopsis</label>
        <Textarea
          name="synopsis"
          id={id + "synopsis"}
          defaultValue={overrides?.synopsis}
        />
      </div>
      <div className={sheetActions({ placement: "submit" })}>
        <Button type="submit" size="plate" disabled={busy}>
          Save details
        </Button>
      </div>
    </form>
  )
}
