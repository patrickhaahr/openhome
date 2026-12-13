import "@tanstack/react-start/server-only"
import { z } from "zod"
import {
  imageFailure,
  readImage,
  decodeJson,
  requestOpenHome,
  readResource as read,
  resourceFailure,
  saveChange,
  type Change,
} from "./openhome.server"
import {
  householdUser,
  wishlist,
  wishlistItem,
  wishlistMetadata,
  wishlistMetadataRequest,
  type WishlistMetadataResult,
  type WishlistCommand,
  type WishlistMutation,
  type WishlistState,
} from "./wishlist"

export async function previewWishlistUrl(
  request: z.infer<typeof wishlistMetadataRequest>
): Promise<WishlistMetadataResult> {
  const result = await requestOpenHome({
    path: "/api/wishlist/url-metadata",
    method: "POST",
    json: request,
    timeoutMs: 10000,
  })

  if (result.state !== "received")
    return { state: "failed", reason: result.state }

  if (!result.response.ok)
    return { state: "failed", reason: resourceFailure(result.response.status) }

  const data = await decodeJson(result.response, wishlistMetadata)

  return data === undefined
    ? { state: "failed", reason: "unavailable" }
    : { state: "preview", data }
}

export async function readWishlists(): Promise<WishlistState> {
  const [owners, lists] = await Promise.all([
    read("/api/household-users", householdUser.array()),
    read("/api/wishlists", wishlist.array()),
  ])

  if (owners.state !== "available") return owners

  if (lists.state !== "available") return lists

  const results = await Promise.all(
    lists.data.map((list) =>
      read(`/api/wishlists/${list.id}/items`, wishlistItem.array())
    )
  )

  const items = []

  for (const result of results) {
    if (result.state !== "available") return result
    items.push(...result.data)
  }

  return { state: "available", owners: owners.data, lists: lists.data, items }
}

function details(
  command: Extract<WishlistCommand, { kind: "add-item" | "edit-item" }>
) {
  const { title, url, image_url, notes, price, quantity, priority } = command

  return { title, url, image_url, notes, price, quantity, priority }
}

function operation(command: WishlistCommand): Change {
  switch (command.kind) {
    case "create-owner":
      return {
        path: "/api/household-users",
        method: "POST",
        json: { name: command.name },
        schema: householdUser,
      }
    case "rename-owner":
      return {
        path: `/api/household-users/${command.owner_id}`,
        method: "PATCH",
        json: { name: command.name },
        schema: householdUser,
      }
    case "remove-owner":
      return {
        path: `/api/household-users/${command.owner_id}`,
        method: "DELETE",
      }
    case "create-list":
      return {
        path: "/api/wishlists",
        method: "POST",
        json: { owner_id: command.owner_id, name: command.name },
        schema: wishlist,
      }
    case "rename-list":
      return {
        path: `/api/household-users/${command.owner_id}/wishlists/${command.list_id}`,
        method: "PATCH",
        json: { name: command.name },
        schema: wishlist,
      }
    case "remove-list":
      return {
        path: `/api/household-users/${command.owner_id}/wishlists/${command.list_id}`,
        method: "DELETE",
      }
    case "add-item":
      return {
        path: "/api/wishlist/items",
        method: "POST",
        json: {
          owner_id: command.owner_id,
          list_id: command.list_id,
          ...details(command),
          request_id: command.request_id,
        },
        schema: z.object({ item: wishlistItem, replayed: z.boolean() }),
      }
    case "edit-item":
      return {
        path: `/api/household-users/${command.owner_id}/wishlists/${command.list_id}/items/${command.item_id}`,
        method: "PATCH",
        json: details(command),
        schema: wishlistItem,
      }
    case "remove-item":
      return {
        path: `/api/household-users/${command.owner_id}/wishlists/${command.list_id}/items/${command.item_id}`,
        method: "DELETE",
      }
  }
}

export async function writeWishlist(
  command: WishlistCommand
): Promise<WishlistMutation> {
  return saveChange(operation(command), resourceFailure)
}

const wishImageInput = z.object({
  owner: z.uuid(),
  list: z.uuid(),
  item: z.uuid(),
})

const wishImageTypes = [
  "image/jpeg",
  "image/png",
  "image/webp",
  "image/gif",
  "image/avif",
  "image/svg+xml",
]

export async function readWishImage(input: {
  owner: string
  list: string
  item: string
}): Promise<Response> {
  const parsed = wishImageInput.safeParse(input)

  if (!parsed.success) return imageFailure(404)
  const { owner, list, item } = parsed.data

  return readImage({
    path: `/api/household-users/${owner}/wishlists/${list}/items/${item}/image`,
    types: wishImageTypes,
    limit: 5 * 1024 * 1024,
    cacheControl: "private, max-age=3600",
  })
}
