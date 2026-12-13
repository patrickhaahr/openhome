import { createFileRoute } from "@tanstack/react-router"
import { AdguardPanel } from "@/components/adguard-panel"
import { PageHead } from "@/components/page-head"
import { getAdguard, updateAdguard } from "@/lib/adguard.functions"
import { features } from "@/lib/features"

const server = features[9] satisfies { id: "server" }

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
    </div>
  )
}
