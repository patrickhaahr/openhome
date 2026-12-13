import "@tanstack/react-start/server-only"
import { z } from "zod"
import {
  imageFailure,
  readImage,
  decodeJson,
  requestOpenHome,
  createReader,
  resourceFailure,
  saveChange,
} from "./openhome.server"
import {
  binderEntry,
  binderList,
  cardId,
  type BinderFailure,
  type BinderState,
} from "./binder"
import { type BinderCommand, type BinderMutation } from "./binder-edit"
import { cardPrices, type PricesState } from "./card-prices"
import {
  cardSearchResponse,
  type AddFailure,
  type BinderAddReceipt,
  type BinderAddition,
  type CardSearchResult,
} from "./binder-add"
import { householdUser } from "./wishlist"

const read = createReader((): BinderFailure => "unavailable")

export async function readBinder(): Promise<BinderState> {
  const [owners, entries] = await Promise.all([
    read("/api/household-users", householdUser.array()),
    read("/api/binder/entries", binderList),
  ])

  if (owners.state !== "available") return owners

  if (entries.state !== "available") return entries

  return {
    state: "available",
    owners: owners.data,
    entries: entries.data.entries,
    values: entries.data.binder_values,
  }
}

export async function writeBinder(
  command: BinderCommand
): Promise<BinderMutation> {
  const path =
    `/api/household-users/${command.owner_id}/binder/entries/${command.entry_id}` as const

  return saveChange(
    command.action === "edit"
      ? {
          path,
          method: "PATCH",
          json: {
            quantity: command.quantity,
            language: command.language,
            note: command.note,
          },
          schema: binderEntry,
        }
      : { path, method: "DELETE" },
    resourceFailure
  )
}

export async function readCardPrices(input: {
  card: string
}): Promise<PricesState> {
  const parsed = cardId.safeParse(input.card)

  if (!parsed.success) return { state: "unavailable" }

  const result = await read(
    `/api/binder/cards/${parsed.data}/prices`,
    cardPrices
  )

  return result.state === "available"
    ? { state: "read", points: result.data.prices }
    : { state: "unavailable" }
}

export async function searchBinderCards(input: {
  card_code: string
}): Promise<CardSearchResult> {
  const result = await requestOpenHome({
    path: "/api/binder/cards",
    method: "GET",
    query: input,
    timeoutMs: 20000,
  })

  if (result.state !== "received") return { state: "failed" }
  const { response } = result

  if (response.status === 400) return { state: "invalid" }

  if (response.status === 503) return { state: "outage" }

  if (!response.ok) return { state: "failed" }

  const resultSet = await decodeJson(response, cardSearchResponse)

  if (resultSet === undefined) return { state: "failed" }

  return resultSet.cards.length === 0
    ? { state: "unlisted" }
    : { state: "found", cards: resultSet.cards }
}

function additionFailure(status: number): AddFailure {
  return status === 503 ? "catalogue" : resourceFailure(status)
}

const addition = z.object({ entry: binderEntry, replayed: z.boolean() })

export async function addBinderEntry(
  command: BinderAddition
): Promise<BinderAddReceipt> {
  return saveChange(
    {
      path: "/api/binder/entries",
      method: "POST",
      json: command,
      schema: addition,
    },
    additionFailure,
    15000
  )
}

export async function readCardImage(input: {
  card: string
}): Promise<Response> {
  const parsed = cardId.safeParse(input.card)

  if (!parsed.success) return imageFailure(404)

  return readImage({
    path: `/api/binder/cards/${parsed.data}/image`,
    types: ["image/avif"],
    limit: 2 * 1024 * 1024,
    cacheControl: "private, max-age=86400",
  })
}
