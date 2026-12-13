import { createFileRoute } from "@tanstack/react-router"
import { AdguardPanel } from "@/components/adguard-panel"
import { HostControls } from "@/components/host-controls"
import { changeHost, getHost } from "@/lib/hosts.functions"
import { hostName, type Command, type Host } from "@/lib/hosts"
import { PageHead } from "@/components/page-head"
import { getAdguard, updateAdguard } from "@/lib/adguard.functions"
import { features } from "@/lib/features"

const server = features[9] satisfies { id: "server" }

const readHost = (data: Host) =>
  getHost({ data, signal: AbortSignal.timeout(25000) })

const sendHost = (data: Command) =>
  changeHost({ data, signal: AbortSignal.timeout(25000) })

const readAdguard = () => getAdguard()

const changeAdguard = (data: Parameters<typeof updateAdguard>[0]["data"]) =>
  updateAdguard({ data })

export const Route = createFileRoute("/server")({
  head: () => ({ meta: [{ title: `${server.title} · OpenHome` }] }),
  loader: () => getAdguard(),
  gcTime: 0,
  headers: () => ({ "Cache-Control": "no-store" }),
  component: ServerPage,
})

function ServerPage(): React.JSX.Element {
  const initial = Route.useLoaderData()

  return (
    <div
      data-slot="server"
      className="grid min-h-page-fill content-center gap-page-block"
    >
      <PageHead title={server.title} />
      <AdguardPanel
        initial={initial}
        read={readAdguard}
        change={changeAdguard}
      />
      <div className="grid gap-page-block-snug lg:grid-cols-2">
        {hostName.options.map((host) => (
          <HostControls
            key={host}
            host={host}
            read={readHost}
            send={sendHost}
          />
        ))}
      </div>
    </div>
  )
}
