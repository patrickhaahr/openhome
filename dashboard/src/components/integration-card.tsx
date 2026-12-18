import { useState } from "react"
import { BooksIcon } from "@phosphor-icons/react/dist/csr/Books"
import { BookBookmarkIcon } from "@phosphor-icons/react/dist/csr/BookBookmark"
import { FilmSlateIcon } from "@phosphor-icons/react/dist/csr/FilmSlate"
import { SquaresFourIcon } from "@phosphor-icons/react/dist/csr/SquaresFour"
import { ArrowsClockwiseIcon } from "@phosphor-icons/react/dist/csr/ArrowsClockwise"
import { IntegrationConflicts } from "@/components/integration-conflicts"
import { useIdleBlock } from "@/components/idle-block"
import {
  field,
  fieldHint,
  sheetActions,
  sheetConfirm,
} from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { manageIntegration, type Integration } from "@/lib/integrations"

const services = {
  anilist: {
    name: "AniList",
    Icon: BookBookmarkIcon,
    scope: "Manga & light novels",
    detail:
      "Sync your reading list, chapter progress and completion in both directions.",
  },
  hardcover: {
    name: "Hardcover",
    Icon: BooksIcon,
    scope: "Books & novels",
    detail:
      "Sync your library, page progress and completion in both directions.",
  },
  metron: {
    name: "Metron",
    Icon: SquaresFourIcon,
    scope: "Comics",
    detail:
      "Look up issue covers, creators and story arcs. Reading progress stays local.",
  },
  trakt: {
    name: "Trakt",
    Icon: FilmSlateIcon,
    scope: "Movies & TV",
    detail:
      "Sync plans, watched movies and individual episodes both ways. Finishing a show won’t mark episodes watched.",
  },
}

const states = {
  connected: "Connected",
  disconnected: "Not connected",
  unconfigured: "Setup needed",
  retrying: "Retrying",
  reauthorize: "Reconnect",
  permission_required: "Approval needed",
  syncing: "Syncing",
  conflict: "Needs review",
}

const success = {
  start: "Opening sign-in…",
  connect: "Account connected.",
  enable: "Server credentials enabled.",
  test: "Connection test passed.",
  sync: "Sync requested.",
  disconnect: "Disconnected. Your history is still here.",
}

const failures = {
  verification: "Verify this member again.",
  conflict:
    "The account or list changed. Check its current status before trying again.",
  invalid: "Check the credentials and try again.",
  limited: "The service is busy. Please try again later.",
  unavailable:
    "Couldn’t confirm the connection. Check your credentials and try again.",
}

const time = new Intl.DateTimeFormat("en-GB", {
  dateStyle: "medium",
  timeStyle: "short",
})

type Panel = "actions" | "token" | "disconnect"

export function IntegrationCard({
  item,
  owner,
  refresh,
}: {
  item: Integration
  owner: string
  refresh: () => void
}) {
  const {
    provider,
    state,
    configured,
    oauth,
    server_credentials,
    last_success,
    expires_at,
    error,
  } = item

  const { name, Icon, scope, detail } = services[provider]
  const [panel, setPanel] = useState<Panel>("actions")
  const [pending, setPending] = useState(false)
  const [message, setMessage] = useState("")
  useIdleBlock(pending)
  const linked = item.linked
  const permitted = state !== "permission_required"
  const token = provider === "hardcover" || provider === "metron"

  async function run(action: keyof typeof success, secret?: string) {
    setPending(true)
    setMessage("")

    const result = await manageIntegration(
      owner,
      provider,
      action,
      secret === undefined ? undefined : { token: secret }
    )

    setPending(false)

    if (result.ok) {
      if (result.data.url !== undefined) {
        window.location.assign(result.data.url)

        return
      }

      setPanel("actions")
      setMessage(success[action])
    } else {
      setMessage(failures[result.reason])
    }

    refresh()
  }

  return (
    <section
      aria-label={name}
      className="flex min-w-0 flex-col gap-3 rounded-plate bg-wash p-5 sm:p-6"
    >
      <div className="flex flex-wrap items-center gap-3">
        <span className="grid size-12 place-items-center rounded-tile bg-ink text-ground">
          <Icon weight="duotone" size={28} aria-hidden="true" />
        </span>
        <div className="mr-auto">
          <h2 className="text-figure-sm leading-none font-medium tracking-title">
            {name}
          </h2>
          <p className={fieldHint}>{scope}</p>
        </div>
        <span className="flex items-center gap-2 text-small font-medium">
          <span
            aria-hidden="true"
            data-state={state}
            className="size-2 rounded-full bg-muted-ink data-[state=conflict]:bg-danger data-[state=connected]:bg-connected data-[state=reauthorize]:bg-danger data-[state=retrying]:bg-sun"
          />
          {states[state]}
        </span>
      </div>
      <p className="text-muted-ink">{detail}</p>
      {last_success === null ? null : (
        <p className={fieldHint}>
          Last success{" "}
          <time dateTime={last_success}>
            {time.format(new Date(last_success))}
          </time>
        </p>
      )}
      {expires_at === null ? null : (
        <p className={fieldHint}>
          Access expires {time.format(new Date(expires_at * 1000))}
          {provider === "trakt" ? " · Renews automatically" : null}
        </p>
      )}
      {error === null ? null : <p>{error}</p>}
      {state === "unconfigured" ? (
        <p>Ask your administrator to finish server setup for {name}.</p>
      ) : null}
      {state === "conflict" || state === "retrying" ? (
        <IntegrationConflicts
          provider={provider}
          owner={owner}
          name={name}
          refresh={refresh}
        />
      ) : null}
      <fieldset disabled={pending} className="mt-auto grid min-w-0 gap-2">
        <legend className="sr-only">Manage {name}</legend>
        {panel === "disconnect" ? (
          <div className={sheetConfirm}>
            <p>Disconnect {name}? OpenHome keeps your local history.</p>
            <div className={sheetActions()}>
              <Button
                variant="destructive"
                onClick={() => void run("disconnect")}
              >
                Confirm disconnect
              </Button>
              <Button variant="outline" onClick={() => setPanel("actions")}>
                Cancel
              </Button>
            </div>
          </div>
        ) : panel === "token" ? (
          <form
            method="post"
            className="grid gap-3"
            onSubmit={(event) => {
              event.preventDefault()
              const form = event.currentTarget
              const input = form.elements.namedItem("token")

              const value =
                input instanceof HTMLInputElement ? input.value.trim() : ""

              form.reset()

              if (value !== "") void run("connect", value)
            }}
          >
            <label className={field()}>
              <span>{name} API token</span>
              <Input
                type="password"
                autoComplete="off"
                name="token"
                required
                maxLength={16384}
              />
            </label>
            <div className={sheetActions()}>
              <Button type="submit">Test and connect</Button>
              <Button
                variant="outline"
                type="button"
                onClick={() => setPanel("actions")}
              >
                Cancel
              </Button>
            </div>
          </form>
        ) : (
          <div className={sheetActions()}>
            {linked && permitted ? (
              <>
                {provider === "metron" ? null : (
                  <Button onClick={() => void run("sync")}>
                    <ArrowsClockwiseIcon aria-hidden="true" />
                    Sync now
                  </Button>
                )}
                <Button variant="outline" onClick={() => void run("test")}>
                  Test connection
                </Button>
              </>
            ) : null}
            {configured && permitted && oauth ? (
              <Button
                variant={linked ? "outline" : "default"}
                onClick={() => void run("start")}
              >
                {linked ? "Reconnect" : "Sign in with"} {name}
              </Button>
            ) : null}
            {configured && token ? (
              <Button
                variant={linked ? "outline" : "default"}
                onClick={() => setPanel("token")}
              >
                {linked ? "Replace token" : `Connect ${name}`}
              </Button>
            ) : null}
            {server_credentials &&
            (!linked || state === "reauthorize") &&
            permitted ? (
              <Button variant="outline" onClick={() => void run("enable")}>
                Use server credentials
              </Button>
            ) : null}
            {linked ? (
              <Button variant="ghost" onClick={() => setPanel("disconnect")}>
                Disconnect
              </Button>
            ) : null}
          </div>
        )}
        <p role="status" className="text-small empty:hidden">
          {pending ? "Working…" : message}
        </p>
      </fieldset>
    </section>
  )
}
