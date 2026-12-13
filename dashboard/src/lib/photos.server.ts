import "@tanstack/react-start/server-only"
import { z } from "zod"
import {
  imageFailure,
  readImage,
  decodeJson,
  requestOpenHome,
} from "./openhome.server"
import {
  ALL_PHOTOS,
  ON_THIS_DAY,
  albumRead,
  albumWall,
  mergedRead,
  mergedWall,
  onThisDayRead,
  onThisDayResult,
  onThisDayWall,
  photoRead,
  unavailablePhotos,
  type AlbumRead,
  type OnThisDayResult,
  type WallRead,
} from "./photos"

async function readJson<T>(
  request: Parameters<typeof requestOpenHome>[0],
  schema: z.ZodType<T>
): Promise<T | typeof unavailablePhotos> {
  const result = await requestOpenHome(request)

  if (result.state !== "received") return unavailablePhotos

  return (await decodeJson(result.response, schema)) ?? unavailablePhotos
}

export async function readAlbums(): Promise<AlbumRead> {
  return readJson(
    { path: "/api/photos/albums", method: "GET", timeoutMs: 45000 },
    albumRead
  )
}

type PhotoQuery = { page: string; date?: string; slideshow?: "true" }

function photoQuery(page: number, slideshow: boolean): PhotoQuery {
  const query: PhotoQuery = { page: String(page) }

  if (slideshow) query.slideshow = "true"

  return query
}

export async function readOnThisDay(
  date: string | undefined,
  page: number,
  slideshow = false
): Promise<OnThisDayResult> {
  const query = photoQuery(page, slideshow)

  if (date !== undefined) query.date = date

  const read = await readJson(
    {
      path: "/api/photos/on-this-day",
      method: "GET",
      timeoutMs: 45000,
      query,
    },
    onThisDayRead
  )

  return onThisDayResult(read)
}

export async function readWall(
  album: string,
  page: number,
  slideshow = false
): Promise<WallRead> {
  if (album === ON_THIS_DAY)
    return onThisDayWall(await readOnThisDay(undefined, page, slideshow))

  if (album === ALL_PHOTOS) {
    const read = await readJson(
      {
        path: "/api/photos/all",
        method: "GET",
        timeoutMs: 45000,
        query: photoQuery(page, slideshow),
      },
      mergedRead
    )

    return mergedWall(read)
  }

  const read = await readJson(
    {
      path: `/api/photos/albums/${encodeURIComponent(album)}`,
      method: "GET",
      timeoutMs: 7000,
      query: photoQuery(page, slideshow),
    },
    photoRead
  )

  return albumWall(read)
}

const mediaInput = z.object({
  album: z.uuid(),
  asset: z.uuid(),
  size: z.enum(["thumbnail", "preview"]),
})

export async function readPhotoMedia(input: {
  album: string
  asset: string
  size: string
}): Promise<Response> {
  const parsed = mediaInput.safeParse(input)

  if (!parsed.success) return imageFailure(404)
  const { album, asset, size } = parsed.data

  return readImage({
    path: `/api/photos/albums/${album}/assets/${asset}/${size}`,
    types: ["image/jpeg", "image/webp", "image/png"],
    limit: (size === "thumbnail" ? 2 : 12) * 1024 * 1024,
    cacheControl: "no-store",
  })
}
