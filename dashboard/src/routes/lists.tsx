import { createFileRoute, Link, useRouter } from "@tanstack/react-router"
import { useServerFn } from "@tanstack/react-start"
import { BookOpenTextIcon } from "@phosphor-icons/react/dist/csr/BookOpenText"
import { CalendarHeartIcon } from "@phosphor-icons/react/dist/csr/CalendarHeart"
import { FilmSlateIcon } from "@phosphor-icons/react/dist/csr/FilmSlate"
import { GiftIcon } from "@phosphor-icons/react/dist/csr/Gift"
import { DateBoard } from "@/components/date-board"
import { GiftBoard } from "@/components/gift-board"
import { PageHead } from "@/components/page-head"
import { Programme } from "@/components/programme"
import { ReadingBoard } from "@/components/reading-board"
import { ViewTabs, viewTab } from "@/components/view-tabs"
import {
  loadImportantDates,
  mutateImportantDate,
} from "@/lib/important-dates.functions"
import { listsSearch } from "@/lib/lists"
import {
  changeReading,
  loadReading,
  searchCatalog,
} from "@/lib/reading.functions"
import {
  loadWatchlists,
  mutateWatchlist,
  searchWatchlist,
  submitImdb,
} from "@/lib/watchlist.functions"
import {
  getWishlistUrlMetadata,
  loadWishlists,
  mutateWishlist,
} from "@/lib/wishlist.functions"

export const Route = createFileRoute("/lists")({
  head: () => ({ meta: [{ title: "Lists · OpenHome" }] }),
  validateSearch: listsSearch,
  loaderDeps: ({ search }) => ({
    tab: search.tab,
    person: search.tab === "read" ? search.person : undefined,
  }),
  loader: async ({ deps }) => {
    if (deps.tab === "watch")
      return { tab: "watch" as const, data: await loadWatchlists() }

    if (deps.tab === "read")
      return { tab: "read" as const, data: await loadReading(deps.person) }

    if (deps.tab === "dates")
      return { tab: "dates" as const, data: await loadImportantDates() }

    return { tab: "wish" as const, data: await loadWishlists() }
  },
  headers: () => ({ "Cache-Control": "no-store" }),
  component: ListsPage,
})

const tabs = [
  { tab: "wish", label: "Wish", Icon: GiftIcon },
  { tab: "watch", label: "Watch", Icon: FilmSlateIcon },
  { tab: "read", label: "Read", Icon: BookOpenTextIcon },
  { tab: "dates", label: "Dates", Icon: CalendarHeartIcon },
] as const

function ListsPage(): React.JSX.Element {
  const loaded = Route.useLoaderData()
  const search = Route.useSearch()
  const navigate = Route.useNavigate()
  const router = useRouter()
  const mutateWish = useServerFn(mutateWishlist)
  const preview = useServerFn(getWishlistUrlMetadata)
  const mutateWatch = useServerFn(mutateWatchlist)
  const find = useServerFn(searchWatchlist)
  const importCsv = useServerFn(submitImdb)
  const mutateDate = useServerFn(mutateImportantDate)
  const mutateReading = useServerFn(changeReading)
  const lookup = useServerFn(searchCatalog)
  const refresh = () => router.invalidate({ sync: true })

  const switcher = (
    <ViewTabs
      as="nav"
      aria-label="Lists"
      className="max-sm:-order-2 max-sm:*:px-2"
    >
      {tabs.map((item) => (
        <Link
          key={item.label}
          to="/lists"
          search={(previous) => ({ ...previous, tab: item.tab })}
          activeOptions={{
            exact: true,
            includeSearch: true,
            explicitUndefined: true,
          }}
          {...viewTab()}
          aria-current={item.tab === loaded.tab ? "page" : undefined}
          resetScroll={false}
        >
          <item.Icon size={20} weight="bold" aria-hidden="true" />
          {item.label}
        </Link>
      ))}
    </ViewTabs>
  )

  return (
    <section data-slot="lists">
      <PageHead title="Lists" />
      {loaded.tab === "read" ? (
        <ReadingBoard
          key={
            loaded.data.state === "available"
              ? loaded.data.owner?.id
              : undefined
          }
          lead={switcher}
          data={loaded.data}
          search={search}
          choose={(next) =>
            void navigate({
              search: (previous) => ({ ...previous, ...next }),
              replace: true,
              resetScroll: false,
            })
          }
          change={(owner, command) =>
            mutateReading({ data: { owner, command } })
          }
          find={(owner, query) => lookup({ data: { owner, query } })}
          refresh={refresh}
        />
      ) : loaded.tab === "dates" ? (
        <DateBoard
          lead={switcher}
          data={loaded.data}
          search={search}
          choose={(next) =>
            void navigate({
              search: (previous) => ({ ...previous, ...next, list: undefined }),
              replace: true,
              resetScroll: false,
            })
          }
          change={(command) => mutateDate({ data: command })}
          refresh={refresh}
        />
      ) : loaded.tab === "watch" ? (
        <Programme
          lead={switcher}
          data={loaded.data}
          search={search}
          choose={(next) =>
            void navigate({
              search: (previous) => ({ ...previous, ...next, list: undefined }),
              replace: true,
              resetScroll: false,
            })
          }
          change={(command) => mutateWatch({ data: command })}
          find={(input) => find({ data: input })}
          send={(input) => importCsv({ data: input })}
          refresh={refresh}
        />
      ) : (
        <GiftBoard
          lead={switcher}
          data={loaded.data}
          search={search}
          choose={(next) =>
            void navigate({
              search: (previous) => ({ ...previous, ...next }),
              replace: true,
              resetScroll: false,
            })
          }
          change={(command) => mutateWish({ data: command })}
          metadata={(request) => preview({ data: request })}
          refresh={refresh}
        />
      )}
    </section>
  )
}
