const NAMES_ITS_VISITORS = "https://tile.openstreetmap.org/"
const SHOWN_SMALL = ["/cover-image", "/wish-image"]
const SMALL = 512

const slots = new Map()
let paper = null
let onShown = () => {}
let lastTurn = Promise.resolve()

export const pictureAt = (slot) => {
  const held = slots.get(slot)

  return held?.texture ? held : null
}

export function openPictures(gl) {
  paper = gl
  for (const held of slots.values()) held.texture = null
}

function drop(slot) {
  const held = slots.get(slot)
  if (held?.texture) paper.deleteTexture(held.texture)
  slots.delete(slot)
}

function upload(image) {
  const texture = paper.createTexture()
  paper.bindTexture(paper.TEXTURE_2D, texture)
  paper.pixelStorei(paper.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false)
  paper.texImage2D(
    paper.TEXTURE_2D,
    0,
    paper.RGBA,
    paper.RGBA,
    paper.UNSIGNED_BYTE,
    image
  )
  paper.generateMipmap(paper.TEXTURE_2D)
  paper.texParameteri(
    paper.TEXTURE_2D,
    paper.TEXTURE_MIN_FILTER,
    paper.LINEAR_MIPMAP_LINEAR
  )
  paper.texParameteri(
    paper.TEXTURE_2D,
    paper.TEXTURE_WRAP_S,
    paper.CLAMP_TO_EDGE
  )
  paper.texParameteri(
    paper.TEXTURE_2D,
    paper.TEXTURE_WRAP_T,
    paper.CLAMP_TO_EDGE
  )

  return texture
}

async function shrunk(image, url) {
  const share = SMALL / Math.max(image.naturalWidth, image.naturalHeight)
  if (share >= 1 || !SHOWN_SMALL.some((place) => url.startsWith(place)))
    return image

  return createImageBitmap(image, {
    resizeWidth: Math.round(image.naturalWidth * share),
    resizeHeight: Math.round(image.naturalHeight * share),
    resizeQuality: "high",
    premultiplyAlpha: "none",
  }).catch(() => image)
}

function ownFrame() {
  lastTurn = lastTurn.then(() => new Promise(requestAnimationFrame))

  return lastTurn
}

async function hang(slot, url) {
  const held = { url, texture: null, aspect: 1 }
  slots.set(slot, held)
  const image = new Image()
  image.crossOrigin = "anonymous"
  image.referrerPolicy = url.startsWith(NAMES_ITS_VISITORS)
    ? "strict-origin-when-cross-origin"
    : "no-referrer"
  image.src = url
  const picture = await image.decode().then(
    () => shrunk(image, url),
    () => null
  )
  if (slots.get(slot) === held) await ownFrame()
  if (slots.get(slot) !== held) return
  if (picture) {
    held.aspect = image.naturalWidth / image.naturalHeight
    held.texture = upload(picture)
    picture.close?.()
  }
  onShown(slot, url, picture ? held.aspect : null)
}

export function showPictures(wanted) {
  const urls = new Map(wanted.map(({ slot, url }) => [slot, url]))
  for (const slot of [...slots.keys()]) if (!urls.has(slot)) drop(slot)
  for (const [slot, url] of urls) {
    if (slots.get(slot)?.url === url) continue
    drop(slot)
    void hang(slot, url)
  }
}

export const whenShown = (tell) => {
  onShown = tell
}
