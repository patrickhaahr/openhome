import { randomUUID } from "node:crypto"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, test, vi } from "vitest"
import { ReadingBoard } from "@/components/reading-board"
import { ReadingDetails } from "@/components/reading-details"
import { ReadingTile } from "@/components/reading-tile"
import { candidate, catalogQuery, command, entry } from "@/lib/reading"
import {
  lookupCatalog,
  readReading,
  requestChapters,
  writeReading,
} from "@/lib/reading.server"
import { writeWishlist } from "@/lib/wishlist.server"
import { startAxumFixture } from "./support/axum-fixture"

test("reopening an ordered list advances across series without changing another reader’s library", async () => {
  const fixture = await startAxumFixture()

  try {
    vi.stubEnv("OPENHOME_API_URL", fixture.url)
    vi.stubEnv("API_KEY", "synthetic-dashboard-api-key")
    await writeWishlist({ kind: "create-owner", name: "Alex" })
    await writeWishlist({ kind: "create-owner", name: "Robin" })
    const household = await readReading()

    if (household.state !== "available") throw new Error("Missing household")
    const [reader, other] = household.owners

    if (reader === undefined || other === undefined)
      throw new Error("Missing readers")

    const created = await writeReading(reader.id, {
      action: "create",
      name: "Road to Secret Wars",
      request_id: randomUUID(),
    })

    if (created.state !== "saved" || created.created === undefined)
      throw new Error("Missing list")
    const list = created.created

    for (const [title, year, issue] of [
      ["Avengers", 2012, "40"],
      ["New Avengers", 2013, "29"],
    ] as const) {
      const result = await writeReading(reader.id, {
        action: "add",
        format: "comic",
        title,
        year,
        issue,
        unit: "issue",
        total: 1,
        progress: 0,
        status: "planning",
        request_id: randomUUID(),
        list_id: list,
      })

      expect(result.state).toBe("saved")
    }

    const before = await readReading(reader.id)

    if (before.state !== "available") throw new Error("Missing library")

    const item = before.entries.find(
      (entry) => entry.id === before.lists[0]?.next_id
    )

    expect(item?.title).toBe("Avengers")

    if (item === undefined) throw new Error("Expected first issue")

    const original = before.lists[0]

    if (original === undefined) throw new Error("Missing reading order")

    const reordered = [...original.entry_ids].reverse()

    expect(
      await writeReading(reader.id, {
        action: "order",
        id: list,
        expected_entry_ids: original.entry_ids,
        entry_ids: reordered,
      })
    ).toEqual({ state: "saved" })
    expect(
      await writeReading(reader.id, {
        action: "order",
        id: list,
        expected_entry_ids: original.entry_ids,
        entry_ids: [item.id],
      })
    ).toEqual({ state: "failed", reason: "conflict" })
    expect(await readReading(reader.id)).toMatchObject({
      lists: [{ id: list, entry_ids: reordered }],
    })
    expect(
      await writeReading(reader.id, {
        action: "order",
        id: list,
        expected_entry_ids: reordered,
        entry_ids: original.entry_ids,
      })
    ).toEqual({ state: "saved" })

    const update = {
      action: "update",
      id: item.id,
      status: "complete",
      progress: 1,
      total: 1,
      revision: item.revision,
    } as const

    expect(await writeReading(reader.id, update)).toEqual({ state: "saved" })
    expect(await writeReading(reader.id, update)).toEqual({
      state: "failed",
      reason: "conflict",
    })
    const after = await readReading(reader.id)

    const html = renderToStaticMarkup(
      <ReadingBoard
        data={after}
        lead={null}
        search={{ person: reader.id, list }}
        choose={() => {}}
        change={writeReading}
        refresh={async () => {}}
        find={async () => null}
      />
    )

    expect(html).toContain('data-slot="reading-next"')
    expect(html).toMatch(
      /data-slot="reading-next"[^>]*>New Avengers \(2013\) #29</
    )
    expect(html).not.toContain("synthetic-dashboard-api-key")
    expect(await readReading(other.id)).toMatchObject({
      state: "available",
      entries: [],
      lists: [],
    })
  } finally {
    await fixture.stop()
    vi.unstubAllEnvs()
  }
})

test("the Dashboard imports Goodreads without replacing progress or enabling unavailable services", async () => {
  const fixture = await startAxumFixture()

  try {
    vi.stubEnv("OPENHOME_API_URL", fixture.url)
    vi.stubEnv("API_KEY", "synthetic-dashboard-api-key")
    await writeWishlist({ kind: "create-owner", name: "Robin" })
    const household = await readReading()

    if (household.state !== "available" || household.owner === undefined)
      throw new Error("Missing reader")
    const owner = household.owner.id

    expect(household.connections).toContainEqual(
      expect.objectContaining({
        provider: "anilist",
        state: "permission_required",
      })
    )
    expect(
      command.safeParse({ action: "connect", provider: "anilist" }).success
    ).toBe(false)

    const csv =
      'Book Id,Title,Exclusive Shelf\n42,"A book, in parts",currently-reading'

    expect(await writeReading(owner, { action: "import", csv })).toEqual({
      state: "saved",
      imported: { added: 1, skipped: 0 },
    })
    const library = await readReading(owner)

    if (library.state !== "available" || library.entries[0] === undefined)
      throw new Error("Missing book")
    const book = library.entries[0]

    expect(
      await writeReading(owner, {
        action: "update",
        id: book.id,
        status: "reading",
        revision: book.revision,
        progress: 79,
        total: null,
      })
    ).toEqual({ state: "saved" })
    const target = { owner, id: book.id }
    const mark = { revision: 0, chapter: 1, completed: true }

    expect(await requestChapters({ ...target, mark })).toMatchObject({
      state: "available",
      data: { completed: [1], revision: 1 },
    })
    expect(
      await requestChapters({ ...target, mark: { ...mark, chapter: 3 } })
    ).toEqual({
      state: "unavailable",
      reason: "conflict",
    })
    expect(
      await requestChapters({
        ...target,
        mark: { ...mark, chapter: 3, revision: 1 },
      })
    ).toMatchObject({
      state: "available",
      data: { completed: [1, 3], next_chapter: 2, total: null },
    })
    expect(await writeReading(owner, { action: "import", csv })).toEqual({
      state: "saved",
      imported: { added: 0, skipped: 1 },
    })
    expect(await requestChapters(target)).toMatchObject({
      state: "available",
      data: { completed: [1, 3], completed_count: 2, revision: 2 },
    })
    expect(
      await requestChapters({
        ...target,
        mark: { ...mark, revision: 2, completed: false },
      })
    ).toMatchObject({
      state: "available",
      data: { completed: [3], next_chapter: 1 },
    })
    expect(await readReading(owner)).toMatchObject({
      state: "available",
      entries: [
        {
          title: "A book, in parts",
          status: "reading",
          progress: 79,
          total: null,
        },
      ],
    })
  } finally {
    await fixture.stop()
    vi.unstubAllEnvs()
  }
})

test("the library keeps edits through reimport, rejects stale metadata and gates external search", async () => {
  const fixture = await startAxumFixture()

  try {
    vi.stubEnv("OPENHOME_API_URL", fixture.url)
    vi.stubEnv("API_KEY", "synthetic-dashboard-api-key")
    await writeWishlist({ kind: "create-owner", name: "Alex" })
    const household = await readReading()

    if (household.state !== "available" || !household.owner)
      throw new Error("Missing reader")
    const owner = household.owner.id

    expect(
      await lookupCatalog(owner, { provider: "anilist", q: "North" })
    ).toBeNull()

    const csv =
      "Book Id,Title,Exclusive Shelf,Author,Publisher\n42,North,to-read,A. Name,Abbey"

    await writeReading(owner, { action: "import", csv })
    const before = await readReading(owner)

    if (before.state !== "available" || !before.entries[0])
      throw new Error("Missing book")
    const { id, revision } = before.entries[0]

    const correction = {
      action: "metadata",
      id,
      revision,
      overrides: {
        title: "Northern Lights",
        synopsis: "<img src=x onerror=alert(1)>",
      },
    } as const

    expect(await writeReading(owner, correction)).toEqual({ state: "saved" })
    expect(await writeReading(owner, correction)).toEqual({
      state: "failed",
      reason: "conflict",
    })
    await writeReading(owner, { action: "import", csv })
    const after = await readReading(owner)

    if (after.state !== "available" || !after.entries[0])
      throw new Error("Missing edited book")

    const html = renderToStaticMarkup(
      <ReadingDetails item={after.entries[0]}>{null}</ReadingDetails>
    )

    expect(html).toContain("Northern Lights")
    expect(html).toContain("A. Name")
    expect(html).toContain("&lt;img")
    expect(html).not.toContain("<img")
    expect(html).toContain("<summary")
    expect(html).not.toMatch(/<details[^>]*open/)
  } finally {
    await fixture.stop()
    vi.unstubAllEnvs()
  }
})

test("catalog selection keeps edition IDs and drops unsafe image links without dropping the result", () => {
  const item = {
    provider: "hardcover",
    external_id: "63",
    edition_id: "788",
    title: "North",
    format: "book",
    unit: "page",
    cover_url: "https://assets.hardcover.app/books/cover.jpg",
  }

  expect(candidate.parse(item)).toMatchObject(item)

  for (const url of [
    "https://assets.hardcover.app.evil.com/x",
    "https://user:pass@assets.hardcover.app/x",
    "javascript:alert(1)",
    "http://localhost:3000/admin",
    "/reading-art/../admin.svg",
  ]) {
    expect(
      candidate.parse({ ...item, cover_url: url }).cover_url
    ).toBeUndefined()
  }

  expect(
    catalogQuery.safeParse({ ...item, external_id: "../entries" }).success
  ).toBe(false)
})

test("selected AniList works require an explicit progress edit before first sync", () => {
  const selected = entry.parse({
    id: randomUUID(),
    owner_id: randomUUID(),
    title: "Night Train",
    format: "manga",
    unit: "chapter",
    year: null,
    issue: null,
    status: "reading",
    progress: 4,
    total: 12,
    revision: 1,
    source: null,
    catalog_applied: true,
    metadata: {
      provider: "anilist",
      external_id: "104",
      title: "Night Train",
      format: "manga",
      unit: "chapter",
      cover_url: "https://s4.anilist.co/cover.jpg",
    },
  })

  const html = renderToStaticMarkup(
    <ReadingTile
      item={selected}
      number={1}
      busy={false}
      markRead={() => {}}
      edit={() => {}}
      detail={() => {}}
    />
  )

  expect(html).toContain("View details for Night Train")
  expect(html).toContain("Update progress for Night Train")
  expect(html).toContain("https://s4.anilist.co/cover.jpg")
  expect(html).not.toContain("Mark Night Train read")
})
