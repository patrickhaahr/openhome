const ATLAS_SIZE = 2048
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
export const LETTER_FLOATS = 17

export const loadFamilies = () =>
  Promise.all(
    [...FAMILIES.values()].map((name) => document.fonts.load(`16px "${name}"`))
  )

const fontOf = (face, pixels) =>
  `${pixels}px "${FAMILIES.get(face) ?? "Text"}", ${FALLBACK}`

export function openLetters(gl) {
  const texture = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, ATLAS_SIZE, ATLAS_SIZE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)

  const sheet = document.createElement("canvas")
  const pen = sheet.getContext("2d")
  const known = new Map()
  let shelf = { x: GAP, y: GAP, height: 0 }
  let rows = new Float32Array(LETTER_FLOATS * 64)

  function forget() {
    known.clear()
    shelf = { x: GAP, y: GAP, height: 0 }
  }

  function room(width, height) {
    if (shelf.x + width + GAP > ATLAS_SIZE)
      shelf = { x: GAP, y: shelf.y + shelf.height + GAP, height: 0 }
    if (shelf.y + height + GAP > ATLAS_SIZE) return null
    const spot = { x: shelf.x, y: shelf.y }
    shelf.x += width + GAP
    shelf.height = Math.max(shelf.height, height)

    return spot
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
    const wide = Math.min(Math.ceil(width) + pad * 2, ATLAS_SIZE - GAP * 2)
    const spot = room(wide, height)
    if (spot === null) return null
    if (sheet.width < wide || sheet.height < height) {
      sheet.width = Math.max(sheet.width, wide)
      sheet.height = Math.max(sheet.height, height)
    }
    pen.clearRect(0, 0, wide, height)
    pen.font = font
    pen.fillStyle = "#fff"
    pen.textBaseline = "alphabetic"
    const baseline = Math.round(height / 2 + (pixels * CAP_HEIGHT) / 2)
    write(text, pad, baseline, spacing * pixels)
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true)
    gl.texSubImage2D(
      gl.TEXTURE_2D,
      0,
      spot.x,
      spot.y,
      wide,
      height,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      sheet
    )

    return {
      pixels,
      width,
      pad,
      wide,
      height,
      raise: height / 2 + (pixels * CAP_HEIGHT) / 2 - baseline,
      isMask: !COLOURED.test(text),
      source: [
        spot.x / ATLAS_SIZE,
        spot.y / ATLAS_SIZE,
        (spot.x + wide) / ATLAS_SIZE,
        (spot.y + height) / ATLAS_SIZE,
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
      run.slot,
    ]
  }

  function layOut(runs, scale, isMoving) {
    if (rows.length < runs.length * LETTER_FLOATS)
      rows = new Float32Array(runs.length * LETTER_FLOATS * 2)
    rows.fill(0)
    for (const [index, run] of runs.entries()) {
      const pixels = run.size * scale
      if (pixels < 1 || run.ink[3] <= 0 || run.text.trim() === "") continue
      const image = find(run, pixels, isMoving)
      if (image === null) return false
      rows.set(place(run, image, scale, isMoving), index * LETTER_FLOATS)
    }

    return true
  }

  return {
    texture,
    rowsFor(runs, scale, isMoving) {
      if (!layOut(runs, scale, isMoving)) {
        forget()
        layOut(runs, scale, isMoving)
      }

      return rows.subarray(0, runs.length * LETTER_FLOATS)
    },
  }
}
