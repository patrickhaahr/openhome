import { WHOLE_SPOT } from "./mesh.js"

const MASKS_SIZE = 2048
const COLOURED_SIZE = 512
const GAP = 2
const CAP_HEIGHT = 0.7
const FALLBACK = "system-ui, sans-serif"
const FAMILIES = new Map([
  [0, "Text"],
  [2, "Strong"],
  [16, "Display"],
  [17, "Title"],
])
const COLOURED = /\p{Emoji_Presentation}|\uFE0F/u
export const LETTER_NUMBERS = 17

export const loadFamilies = () =>
  Promise.all(
    [...FAMILIES.values()].map((name) => document.fonts.load(`16px "${name}"`))
  )

const fontOf = (face, pixels) =>
  `${pixels}px "${FAMILIES.get(face) ?? "Text"}", ${FALLBACK}`

function coversOf(data) {
  const covers = new Uint8Array(data.length / 4)
  for (let index = 0; index < covers.length; index++)
    covers[index] = data[index * 4 + 3]

  return covers
}

function openSheet(gl, format, size) {
  let shelf = { x: GAP, y: GAP, height: 0 }
  let texture = null

  function openTexture() {
    texture = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      format,
      size,
      size,
      0,
      format,
      gl.UNSIGNED_BYTE,
      null
    )
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  }

  return {
    size,
    texture: () => texture,
    forget() {
      shelf = { x: GAP, y: GAP, height: 0 }
    },
    room(width, height) {
      if (shelf.x + width + GAP > size)
        shelf = { x: GAP, y: shelf.y + shelf.height + GAP, height: 0 }
      if (shelf.y + height + GAP > size) return null
      const spot = { x: shelf.x, y: shelf.y }
      shelf.x += width + GAP
      shelf.height = Math.max(shelf.height, height)

      return spot
    },
    fill({ x, y }, { data, width, height }) {
      if (texture === null) openTexture()
      gl.bindTexture(gl.TEXTURE_2D, texture)
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, format === gl.RGBA)
      gl.texSubImage2D(
        gl.TEXTURE_2D,
        0,
        x,
        y,
        width,
        height,
        format,
        gl.UNSIGNED_BYTE,
        format === gl.ALPHA ? coversOf(data) : new Uint8Array(data.buffer)
      )
    },
  }
}

export function openLetters(gl) {
  const masks = openSheet(gl, gl.ALPHA, MASKS_SIZE)
  const coloured = openSheet(gl, gl.RGBA, COLOURED_SIZE)
  const paper = document.createElement("canvas")
  const pen = paper.getContext("2d", { willReadFrequently: true })
  const known = new Map()
  let edition = 0
  let rows = new Float32Array(LETTER_NUMBERS * 64)

  function forget() {
    known.clear()
    masks.forget()
    coloured.forget()
    edition++
  }

  function widthOf(text, spacing) {
    if (spacing === 0) return pen.measureText(text).width

    return [...text].reduce(
      (width, letter) => width + pen.measureText(letter).width + spacing,
      -spacing
    )
  }

  function write(text, x, y, spacing) {
    if (spacing === 0) return pen.fillText(text, x, y)
    for (const letter of text) {
      pen.fillText(letter, x, y)
      x += pen.measureText(letter).width + spacing
    }
  }

  function draw({ text, face, spacing }, pixels) {
    const font = fontOf(face, pixels)
    pen.font = font
    const width = widthOf(text, spacing * pixels)
    const pad = Math.ceil(pixels * 0.3)
    const height = Math.ceil(pixels * 1.5)
    const isMask = !COLOURED.test(text)
    const sheet = isMask ? masks : coloured
    const wide = Math.min(Math.ceil(width) + pad * 2, sheet.size - GAP * 2)
    const spot = sheet.room(wide, height)
    if (spot === null) return null
    if (paper.width < wide || paper.height < height) {
      paper.width = Math.max(paper.width, wide)
      paper.height = Math.max(paper.height, height)
    }
    pen.clearRect(0, 0, wide, height)
    pen.font = font
    pen.fillStyle = "#fff"
    pen.textBaseline = "alphabetic"
    const baseline = Math.round(height / 2 + (pixels * CAP_HEIGHT) / 2)
    write(text, pad, baseline, spacing * pixels)
    sheet.fill(spot, pen.getImageData(0, 0, wide, height))
    const share = WHOLE_SPOT / sheet.size

    return {
      pixels,
      width,
      pad,
      wide,
      height,
      raise: height / 2 + (pixels * CAP_HEIGHT) / 2 - baseline,
      isMask,
      source: [
        spot.x * share,
        spot.y * share,
        (spot.x + wide) * share,
        (spot.y + height) * share,
      ],
    }
  }

  function find(run, pixels, isMoving) {
    const key = `${run.face}|${run.spacing}|${run.text}`
    const drawn = known.get(key) ?? []
    const fits = isMoving
      ? drawn.find((it) => it.pixels > pixels * 0.6 && it.pixels < pixels * 2)
      : drawn.find((it) => Math.abs(it.pixels - pixels) < 0.05)
    if (fits) return fits
    const fresh = draw(run, pixels)
    if (fresh !== null) known.set(key, [fresh, ...drawn].slice(0, 3))

    return fresh
  }

  function place(run, image, scale, isMoving) {
    const ratio = (run.size * scale) / image.pixels / scale
    const start = run.x + (run.w - image.width * ratio) * (run.align / 2)
    const settle = (value) =>
      isMoving ? value : Math.round(value * scale) / scale

    return [
      settle(start - image.pad * ratio),
      settle(run.y + run.h / 2 - (image.height / 2 - image.raise) * ratio),
      image.wide * ratio,
      image.height * ratio,
      ...image.source,
      ...run.ink,
      run.x + run.w / 2,
      run.y + run.h / 2,
      run.turn,
      image.isMask ? 1 : 0,
      run.slot | 0,
    ]
  }

  function layOut(runs, scale, isMoving) {
    if (rows.length < runs.length * LETTER_NUMBERS)
      rows = new Float32Array(runs.length * LETTER_NUMBERS * 2)
    rows.fill(0)
    for (const [index, run] of runs.entries()) {
      const pixels = run.size * scale
      if (pixels < 1 || run.ink[3] <= 0 || run.text.trim() === "") continue
      const image = find(run, pixels, isMoving)
      if (image === null) return false
      rows.set(place(run, image, scale, isMoving), index * LETTER_NUMBERS)
    }

    return true
  }

  return {
    masks: masks.texture,
    coloured: coloured.texture,
    edition: () => edition,
    rowsFor(runs, scale, isMoving) {
      if (!layOut(runs, scale, isMoving)) {
        forget()
        layOut(runs, scale, isMoving)
      }

      return rows.subarray(0, runs.length * LETTER_NUMBERS)
    },
  }
}
