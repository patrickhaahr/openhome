import { useEffect, useRef, useState } from "react"
import { createFileRoute, getRouteApi } from "@tanstack/react-router"
import { MapTrifoldIcon } from "@phosphor-icons/react/dist/csr/MapTrifold"
import { CheckAgainButton } from "@/components/check-again-button"
import { DepartureBoard } from "@/components/departure-board"
import { SharedMap } from "@/components/shared-map"
import { LoopPlanner } from "@/components/loop-planner"
import { useMapTheme } from "@/components/daylight"
import { PageHead } from "@/components/page-head"
import { StateNote } from "@/components/page-tools"
import { features } from "@/lib/features"
import {
  unavailableMapOrigin,
  type MapOriginRead,
  type MapRoutes,
} from "@/lib/map"
import { activeRouteMap, type ActiveRouteRead } from "@/lib/route-loop"
import { getMapOrigin } from "@/lib/map.functions"
import { unavailableDepartures, type DeparturesRead } from "@/lib/departures"
import { getDepartures } from "@/lib/departures.functions"
import {
  loadActiveRoute,
  requestRouteSelection,
  requestLoops,
} from "@/lib/route-loop.functions"

import mapCss from "maplibre-gl/dist/maplibre-gl.css?url"
import rasterMapCss from "leaflet/dist/leaflet.css?url"

const ROUTES_CREDIT = "Routes by openrouteservice"

const travel = features[2] satisfies { id: "travel" }

export const Route = createFileRoute("/travel")({
  head: () => ({
    meta: [{ title: `${travel.title} · OpenHome` }],
    links: [
      { rel: "stylesheet", href: mapCss },
      { rel: "stylesheet", href: rasterMapCss },
    ],
  }),
  loader: async () => {
    const departures = getDepartures().catch(() => unavailableDepartures)

    const [map, active] = await Promise.all([
      getMapOrigin().catch(() => unavailableMapOrigin),
      loadActiveRoute(),
    ])

    return { map, active, departures }
  },
  headers: () => ({ "Cache-Control": "no-store" }),
  component: TravelPage,
})

const rootRoute = getRouteApi("__root__")

function TravelPage(): React.JSX.Element {
  const { map, active, departures } = Route.useLoaderData()

  return (
    <TravelContent
      key={
        active.state === "selected"
          ? `${active.route.id}:${active.route.version}`
          : active.state
      }
      map={map}
      active={active}
      departures={departures}
    />
  )
}

function TravelContent({
  map: read,
  active,
  departures,
}: {
  map: MapOriginRead
  active: ActiveRouteRead
  departures: Promise<DeparturesRead>
}): React.JSX.Element {
  const { openedAt } = rootRoute.useLoaderData()
  const [routes, setRoutes] = useState<MapRoutes | undefined>(undefined)
  const [tools, setTools] = useState(false)
  const theme = useMapTheme()
  const stageRef = useRef<HTMLElement>(null)

  useDockHeight(stageRef)

  const displayedRoutes =
    routes ??
    (active.state === "selected" ? activeRouteMap(active.route) : undefined)

  const configured = read.state === "configured"

  return (
    <section
      ref={stageRef}
      data-slot={configured ? "travel-stage" : undefined}
      className={configured ? "relative" : undefined}
    >
      <PageHead title={travel.title} />
      {read.state === "configured" ? (
        <figure
          data-slot="travel"
          className="relative h-travel-frame min-h-96 overflow-hidden"
        >
          <SharedMap
            key={`${read.origin.latitude},${read.origin.longitude}`}
            origin={read.origin}
            routes={displayedRoutes}
            theme={theme}
            credit={ROUTES_CREDIT}
            controls={tools}
          />
          {read.origin.source === "demo" ? (
            <p className="absolute top-travel-inset left-travel-inset z-3 rounded-full bg-ground px-4 py-2 text-small font-medium max-phone:top-auto max-phone:bottom-travel-above-dock">
              Demo origin
            </p>
          ) : null}
          <figcaption className="sr-only">
            {read.origin.source === "demo"
              ? "Demo origin · central Copenhagen"
              : "Private origin"}
            {" · "}
            {displayedRoutes?.label ??
              "Stops and live vehicles are not connected yet."}
          </figcaption>
          <LoopPlanner
            plan={requestLoops}
            initialActive={active}
            select={requestRouteSelection}
            reloadActive={loadActiveRoute}
            onRoutesChange={setRoutes}
            open={tools}
            onOpenChange={setTools}
          />
        </figure>
      ) : (
        <MapSetup reason={read.reason} />
      )}
      <DepartureBoard
        departures={departures}
        openedAt={openedAt}
        placement={configured ? "beside-map" : "page"}
      />
    </section>
  )
}

function MapSetup({
  reason,
}: {
  reason: Extract<MapOriginRead, { state: "unavailable" }>["reason"]
}): React.JSX.Element {
  return (
    <StateNote
      icon={<MapTrifoldIcon size={56} weight="light" aria-hidden="true" />}
      title={
        reason === "missing-configuration"
          ? "Map setup needed"
          : "Map unavailable"
      }
    >
      <p role="status" className="sr-only">
        {reason === "missing-configuration"
          ? "Set the private map origin on OpenHome to show the local area. There is no default location."
          : "OpenHome could not provide the map origin. Check Connection or try again."}
      </p>
      <CheckAgainButton compact />
    </StateNote>
  )
}

function useDockHeight(stage: React.RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const element = stage.current
    const dock = element?.querySelector('[data-slot="loop-dock"]')
    const bar = dock?.querySelector('[data-slot="loop-bar"]')
    const form = bar?.querySelector("form")

    if (element === null || dock === null || dock === undefined) return

    if (typeof ResizeObserver === "undefined") return

    const observer = new ResizeObserver(() => {
      element.style.setProperty("--dock-height", `${dock.clientHeight}px`)

      if (bar !== null && bar !== undefined)
        element.style.setProperty(
          "--dock-bar-height",
          `${(form?.clientHeight ?? 0) > 0 ? bar.clientHeight : 0}px`
        )
    })

    observer.observe(dock)

    if (bar !== null && bar !== undefined) observer.observe(bar)

    return () => observer.disconnect()
  }, [stage])
}
