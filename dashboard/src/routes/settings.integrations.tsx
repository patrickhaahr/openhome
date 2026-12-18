import { createFileRoute, Link, useRouter } from "@tanstack/react-router"
import { useEffect, useState } from "react"
import { z } from "zod"
import { LockKeyIcon } from "@phosphor-icons/react/dist/csr/LockKey"
import { ShieldCheckIcon } from "@phosphor-icons/react/dist/csr/ShieldCheck"
import { useIdlePhase } from "@/components/idle-block"
import { IntegrationCard } from "@/components/integration-card"
import { PersonKeys } from "@/components/list-parts"
import { SettingsNav } from "@/components/settings-nav"
import { field, fieldHint, sheetLink } from "@/components/sheet-parts"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { integrationMembers } from "@/lib/integration-members.functions"
import {
  lockMember,
  requestIntegrations,
  verifyMember,
  type Integration,
} from "@/lib/integrations"
import type { HouseholdUser } from "@/lib/wishlist"

export const Route = createFileRoute("/settings/integrations")({
  head: () => ({ meta: [{ title: "Integrations · Settings · OpenHome" }] }),
  validateSearch: z.object({
    owner: z.uuid().optional().catch(undefined),
    oauth: z.enum(["success", "failed"]).optional().catch(undefined),
  }),
  loader: () => integrationMembers(),
  headers: () => ({ "Cache-Control": "no-store" }),
  component: IntegrationsPage,
})

function IntegrationsPage() {
  const members = Route.useLoaderData()
  const { owner, oauth } = Route.useSearch()
  const navigate = Route.useNavigate()
  const owners = members.state === "available" ? members.data : []
  const selected = owners.find((member) => member.id === owner) ?? owners[0]

  return (
    <section className="mx-auto grid max-w-280 gap-6">
      <SettingsNav />
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1
          id="page-heading"
          tabIndex={-1}
          className="text-title leading-none font-medium tracking-headline"
        >
          Integrations
        </h1>
        {selected === undefined ? null : (
          <PersonKeys
            owners={owners}
            selected={selected.id}
            label="Household member"
            everyone={false}
            choose={(next) => {
              if (next === selected.id) return
              void lockMember(selected.id).then(() =>
                navigate({ search: { owner: next }, replace: true })
              )
            }}
          />
        )}
      </div>
      {selected === undefined ? (
        <p role="status">
          {members.state === "available"
            ? "Add a household member under Lists → Wish to get started."
            : "Couldn’t load household members. Check Connection and try again."}
        </p>
      ) : (
        <MemberIntegrations key={selected.id} member={selected} oauth={oauth} />
      )}
    </section>
  )
}

type Access =
  | { kind: "checking" }
  | { kind: "locked"; message?: string }
  | { kind: "unavailable" }
  | { kind: "verified"; integrations: Integration[] }

function MemberIntegrations({
  member,
  oauth,
}: {
  member: HouseholdUser
  oauth: "success" | "failed" | undefined
}) {
  const [access, setAccess] = useState<Access>({ kind: "checking" })
  const [pending, setPending] = useState(false)
  const [revision, setRevision] = useState(0)
  const owner = member.id
  const router = useRouter()
  const asleep = useIdlePhase() !== "awake"
  const refresh = () => setRevision((value) => value + 1)

  useEffect(
    () =>
      router.subscribe("onBeforeNavigate", ({ pathChanged }) => {
        if (pathChanged) void lockMember(owner)
      }),
    [owner, router]
  )

  useEffect(() => {
    if (asleep) {
      void lockMember(owner)

      return
    }

    let current = true
    let timer: ReturnType<typeof setTimeout> | undefined

    async function read() {
      const result = await requestIntegrations(owner)

      if (!current) return

      if (result.ok) {
        setAccess({ kind: "verified", integrations: result.data })
        timer = setTimeout(() => void read(), 15000)
      } else {
        setAccess(
          result.reason === "verification"
            ? { kind: "locked" }
            : { kind: "unavailable" }
        )
      }
    }

    void read()

    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [owner, revision, asleep])

  async function lock() {
    setPending(true)
    const result = await lockMember(owner)
    setPending(false)

    if (result.ok) refresh()
    else setAccess({ kind: "unavailable" })
  }

  async function verify(code: string) {
    setPending(true)
    const result = await verifyMember(owner, code)
    setPending(false)

    if (result.ok) {
      setAccess({ kind: "checking" })
      refresh()
    } else {
      setAccess({
        kind: "locked",
        message:
          result.reason === "limited"
            ? "Too many attempts. Check your code or try again in five minutes."
            : result.reason === "unavailable"
              ? "Verification is unavailable. Check the server setup."
              : "Check the member and verification code and try again.",
      })
    }
  }

  if (asleep) return null

  return (
    <>
      {oauth === undefined ? null : (
        <p role="status" className="rounded-tile bg-wash px-4 py-3">
          {oauth === "success"
            ? "Authorization finished. Check the connection below."
            : "Authorization didn’t finish. Verify your membership and try again."}
        </p>
      )}
      {access.kind === "checking" ? (
        <p role="status">Checking access…</p>
      ) : null}
      {access.kind === "unavailable" ? (
        <div className="grid justify-items-start gap-3">
          <p role="alert">
            Couldn’t load integrations. Check the server connection.
          </p>
          <Button onClick={refresh}>Try again</Button>
        </div>
      ) : null}
      {access.kind === "locked" ? (
        <form
          method="post"
          className="grid gap-5 rounded-plate bg-wash p-6 sm:grid-cols-2 sm:items-center sm:gap-10 sm:p-8"
          onSubmit={(event) => {
            event.preventDefault()
            const form = event.currentTarget
            const code = form.elements.namedItem("code")

            const value =
              code instanceof HTMLInputElement ? code.value.trim() : ""

            form.reset()

            if (value !== "") void verify(value)
          }}
        >
          <div className="grid gap-2">
            <ShieldCheckIcon size={34} aria-hidden="true" />
            <h2 className="text-name font-medium tracking-title">
              Verify as {member.name}
            </h2>
            <p className="text-muted-ink">
              Use your private code from the household administrator to manage
              connections for 15 minutes.
            </p>
          </div>
          <div className="grid gap-3">
            <label className={field()}>
              <span>Member verification code</span>
              <Input
                type="password"
                name="code"
                autoComplete="off"
                maxLength={1024}
                required
                disabled={pending}
              />
            </label>
            <Button type="submit" disabled={pending}>
              {pending ? "Verifying…" : "Verify member"}
            </Button>
            {access.message === undefined ? null : (
              <p role="alert">{access.message}</p>
            )}
          </div>
        </form>
      ) : null}
      {access.kind === "verified" ? (
        <>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="max-w-160 text-muted-ink">
              Sync runs even when the Dashboard is closed. Disconnecting keeps
              your local history. Lock settings before leaving this shared
              screen.
            </p>
            <Button
              variant="outline"
              disabled={pending}
              onClick={() => void lock()}
            >
              <LockKeyIcon aria-hidden="true" /> Lock settings
            </Button>
          </div>
          <div className="grid gap-4 md:grid-cols-2">
            {access.integrations.map((item) => (
              <IntegrationCard
                key={item.provider}
                owner={owner}
                item={item}
                refresh={refresh}
              />
            ))}
          </div>
        </>
      ) : null}
      <section className="flex flex-wrap items-center gap-3 border-t border-line pt-5">
        <div className="mr-auto">
          <h2 className="text-xlarge font-medium tracking-title">
            File imports
          </h2>
          <p className={fieldHint}>
            Import a CSV from Lists. These services don’t sync automatically.
          </p>
        </div>
        <Link
          className={sheetLink}
          to="/lists"
          search={{ tab: "read", person: owner }}
        >
          Goodreads · Read
        </Link>
        <Link
          className={sheetLink}
          to="/lists"
          search={{ tab: "watch", person: owner }}
        >
          IMDb · Watch
        </Link>
      </section>
    </>
  )
}
