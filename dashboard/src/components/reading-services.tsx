import { useId, useState } from "react"
import { ArrowUpRightIcon } from "@phosphor-icons/react/dist/csr/ArrowUpRight"
import type { ListSave } from "@/components/list-parts"
import {
  field,
  fieldHint,
  sheetBody,
  sheetLink,
} from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Link } from "@tanstack/react-router"
import type { Connection, ReadingCommand } from "@/lib/reading"

type Props = Pick<ListSave<ReadingCommand>, "busy" | "save">

type FileState =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "failed"; message: string }

function Goodreads({
  busy,
  save,
  receipt,
}: Props & { receipt: string }): React.JSX.Element {
  const id = useId()
  const [file, setFile] = useState<FileState>({ kind: "idle" })

  async function upload(selected: File): Promise<void> {
    if (selected.size > 8 * 1024 * 1024) {
      setFile({ kind: "failed", message: "Choose a CSV file up to 8 MiB." })

      return
    }

    setFile({ kind: "loading" })

    try {
      const csv = await selected.text()
      await save({ action: "import", csv }, "Goodreads import complete")
      setFile({ kind: "idle" })
    } catch {
      setFile({
        kind: "failed",
        message: "Could not read the file. Choose a Goodreads library export.",
      })
    }
  }

  return (
    <form
      className={sheetBody({ gap: "form" })}
      onSubmit={(event) => {
        event.preventDefault()
        const selected = new FormData(event.currentTarget).get("csv")

        if (selected instanceof File) void upload(selected)
      }}
    >
      <h3 className="text-xlarge font-medium tracking-title">
        Goodreads <span className={fieldHint}>CSV import only</span>
      </h3>
      <p className={fieldHint}>
        Existing Goodreads titles keep their progress. Import up to 10,000 books
        at a time.
      </p>
      <div className={field()}>
        <label htmlFor={id}>Library export (CSV, up to 8 MiB)</label>
        <Input type="file" id={id} name="csv" accept=".csv,text/csv" required />
      </div>
      <div>
        <Button
          type="submit"
          variant="outline"
          disabled={busy || file.kind === "loading"}
        >
          Import Goodreads
        </Button>
      </div>
      <p role="status" className="empty:hidden">
        {file.kind === "failed"
          ? file.message
          : file.kind === "loading"
            ? "Importing…"
            : receipt}
      </p>
    </form>
  )
}

export function ReadingServices({
  connections,
  owner,
  busy,
  save,
  receipt,
}: Props & {
  connections: Connection[] | null
  owner: string
  receipt: string
}): React.JSX.Element {
  return (
    <>
      <section className="grid gap-2">
        <h3 className="text-xlarge font-medium tracking-title">Account sync</h3>
        <p>
          Manage AniList and Hardcover sync, review conflicting progress and
          connect Metron in Settings.
        </p>
        <Link
          to="/settings/integrations"
          search={{ owner }}
          className={sheetLink}
        >
          Open integrations
        </Link>
      </section>
      <Goodreads busy={busy} save={save} receipt={receipt} />
      <section className="grid gap-2">
        <h3 className="text-xlarge font-medium tracking-title">
          Metron <span className={fieldHint}>Comic lookup only</span>
        </h3>
        <p>
          {connections?.some(
            (item) => item.provider === "metron" && item.state === "available"
          ) === true
            ? "Choose Metron in Add a title to look up series and issues."
            : "Connect Metron in Settings to look up comic issues."}
        </p>
      </section>
      <section className="grid gap-2">
        <h3 className="text-xlarge font-medium tracking-title">
          Complete Marvel Reading Order
        </h3>
        <p className={fieldHint}>
          External guide only. Add issues in your preferred order.
        </p>
        <a
          href="https://marvelreading.com/"
          className={sheetLink}
          target="_blank"
          rel="noreferrer"
        >
          Open CMRO <ArrowUpRightIcon aria-hidden="true" />
        </a>
      </section>
    </>
  )
}
