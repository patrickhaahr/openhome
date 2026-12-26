const NAMES_ITS_VISITORS = "https://tile.openstreetmap.org/"
const FILLS_THE_SCREEN = /(\/preview|#close-up)$/
const MOST_SMALL_POINTS = 256

const slots = new Map()
let paper = null
let edition = 0
let onShown = () => {}
let lastTurn = Promise.resolve()

export const pictureAt = (slot) => {
  const held = slots.get(slot)

  return held?.texture ? held : null
}

export const pictureEdition = () => edition

export function openPictures(gl) {
  paper = gl
  for (const held of slots.values()) held.texture = null
}

function drop(slot) {
  const held = slots.get(slot)
  if (held?.texture) {
    paper.deleteTexture(held.texture)
    edition++
  }
  slots.delete(slot)
}

const isPowerOfTwo = (size) => Number.isInteger(Math.log2(size))

function upload(image, width, height) {
  const texture = paper.createTexture()
  const hasMipmaps = isPowerOfTwo(width) && isPowerOfTwo(height)
  paper.bindTexture(paper.TEXTURE_2D, texture)
  paper.pixelStorei(paper.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false)
  paper.texImage2D(
    paper.TEXTURE_2D,
    0,
    paper.RGB,
    paper.RGB,
    paper.UNSIGNED_BYTE,
    image
  )
  if (hasMipmaps) paper.generateMipmap(paper.TEXTURE_2D)
  paper.texParameteri(
    paper.TEXTURE_2D,
    paper.TEXTURE_MIN_FILTER,
    hasMipmaps ? paper.LINEAR_MIPMAP_LINEAR : paper.LINEAR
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

function sizeFor(url, width, height) {
  if (FILLS_THE_SCREEN.test(url)) {
    const most = Math.max(paper.canvas.width, paper.canvas.height)
    const share = Math.min(most / Math.max(width, height), 1)

    return [Math.round(width * share), Math.round(height * share)]
  }
  const most = MOST_SMALL_POINTS * (devicePixelRatio > 1 ? 2 : 1)

  return [width, height].map((side) =>
    Math.min(2 ** Math.round(Math.log2(side)), most)
  )
}

async function fitted(image, url) {
  const { naturalWidth, naturalHeight } = image
  const [width, height] = sizeFor(url, naturalWidth, naturalHeight)
  if (width === naturalWidth && height === naturalHeight) return image

  return createImageBitmap(image, {
    resizeWidth: width,
    resizeHeight: height,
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
    () => fitted(image, url),
    () => null
  )
  if (slots.get(slot) === held) await ownFrame()
  if (slots.get(slot) !== held) return
  if (picture) {
    held.aspect = image.naturalWidth / image.naturalHeight
    held.texture = upload(picture, picture.width, picture.height)
    edition++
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
