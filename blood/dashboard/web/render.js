import { LETTER_FLOATS, loadFamilies, openLetters } from "./letters.js"
import { openPictures, pictureAt } from "./pictures.js"
import { LETTERS, MARKS, PICTURE_SLOT_SHIFT, MARK_PICTURE, QUADS, STROKES } from "./shaders.js"

const OVERLAY = 4
const NO_CLIP = 0xffffffff
const CLIP_ROWS = 512
const RUN_STRIDE = 64
const RUN_OVERLAY = 128
const RUN_CLIP_INDEX = 64
const RUN_BANDED = 8
const FLOAT = WebGL2RenderingContext.FLOAT
const HALF = WebGL2RenderingContext.HALF_FLOAT
const WHOLE = WebGL2RenderingContext.UNSIGNED_INT
const decoder = new TextDecoder()

const PLANES = [
  {
    name: "quads",
    shader: QUADS,
    stride: 80,
    corners: 6,
    fields: [[4, FLOAT], [4, FLOAT], [2, WHOLE], [4, HALF], [4, HALF], [4, HALF], [4, HALF], [4, HALF]],
    flags: 9,
  },
  {
    name: "tris",
    shader: MARKS,
    stride: 64,
    corners: 3,
    fields: [[4, FLOAT], [2, FLOAT], [4, HALF], [4, HALF], [4, HALF], [4, WHOLE]],
    flags: 13,
  },
  {
    name: "strokes",
    shader: STROKES,
    stride: 64,
    corners: 6,
    fields: [[4, FLOAT], [4, FLOAT], [4, HALF], [4, HALF], [4, WHOLE]],
    flags: 14,
  },
  {
    name: "letters",
    shader: LETTERS,
    stride: LETTER_FLOATS * 4,
    corners: 6,
    fields: [[4, FLOAT], [4, FLOAT], [4, FLOAT], [4, FLOAT], [1, FLOAT]],
  },
]

const AS_PRELOADED = { mode: "no-cors", credentials: "include" }

export async function load(path) {
  const response = await fetch(path, AS_PRELOADED)
  if (!response.ok) throw Error(`${path}: HTTP ${response.status}`)

  return response
}

const layerOf = (flags) => ((flags & OVERLAY) !== 0 ? 256 : 0) + ((flags >> 8) & 255)

function spacingOf(style) {
  const magnitude = (style >> 8) & 511
  const em = magnitude > 256 ? 256 + (magnitude - 256) * 3 : magnitude

  return ((style & (1024 << 8)) !== 0 ? -em : em) / 4096
}

export function readRuns(buffer, runsAt, count, textAt, _textBytes) {
  if (count === 0) return []
  const data = new DataView(buffer, runsAt, count * RUN_STRIDE)

  return Array.from({ length: count }, (_, index) => {
    const at = index * RUN_STRIDE
    const number = (offset) => data.getFloat32(at + offset, true)
    const whole = (offset) => data.getUint32(at + offset, true)
    const align = data.getUint8(at + 43)
    const isBanded = (align & (RUN_BANDED | RUN_CLIP_INDEX)) === (RUN_BANDED | RUN_CLIP_INDEX)
    const slot = (align & RUN_CLIP_INDEX) !== 0 ? whole(16) : NO_CLIP
    const style = isBanded ? whole(20) : 0
    const alpha = data.getUint8(at + 47) / 255

    return {
      x: number(0) + number(48),
      y: number(4) + number(52),
      w: number(8),
      h: number(12),
      size: (data.getUint16(at + 40, true) / 16) * (isBanded ? number(24) || 1 : 1),
      face: data.getUint8(at + 42),
      align: align & 3,
      layer: ((align & RUN_OVERLAY) !== 0 ? 256 : 0) + (style & 255),
      slot: slot === NO_CLIP ? -1 : slot,
      ink: [44, 45, 46].map((offset) => (data.getUint8(at + offset) / 255) * alpha).concat(alpha),
      turn: number(60),
      spacing: spacingOf(style),
      text: decoder.decode(new Uint8Array(buffer, textAt + whole(32), whole(36))),
    }
  })
}

function compile(gl, { vertex, fragment }) {
  const program = gl.createProgram()
  for (const [type, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ]) {
    const shader = gl.createShader(type)
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const logs = gl.getAttachedShaders(program).map((shader) => gl.getShaderInfoLog(shader))
    throw Error(`The picture could not start: ${logs.join(" ")} ${gl.getProgramInfoLog(program)}`)
  }

  return program
}

function openPlane(gl, plane) {
  const program = compile(gl, plane.shader)
  const buffer = gl.createBuffer()
  const array = gl.createVertexArray()
  gl.bindVertexArray(array)
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
  plane.fields.forEach((_, index) => {
    gl.enableVertexAttribArray(index)
    gl.vertexAttribDivisor(index, 1)
  })
  const place = Object.fromEntries(
    ["view", "dpr", "clips", "letters", "picture", "pictureAspect"].map((name) => [name, gl.getUniformLocation(program, name)])
  )

  return {
    ...plane,
    program,
    place,
    fill(bytes) {
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
      gl.bufferData(gl.ARRAY_BUFFER, bytes, gl.DYNAMIC_DRAW)
    },
    draw(first, count) {
      gl.bindVertexArray(array)
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
      let offset = first * plane.stride
      plane.fields.forEach(([size, type], index) => {
        if (type === WHOLE) gl.vertexAttribIPointer(index, size, type, plane.stride, offset)
        else gl.vertexAttribPointer(index, size, type, false, plane.stride, offset)
        offset += size * (type === HALF ? 2 : 4)
      })
      gl.drawArraysInstanced(gl.TRIANGLES, 0, plane.corners, count)
    },
  }
}

function stretches(plane, count, keyAt) {
  const found = []
  for (let index = 0; index < count; index++) {
    const { layer, slot } = keyAt(index)
    const last = found.at(-1)
    if (last !== undefined && last.layer === layer && last.slot === slot) last.count++
    else found.push({ plane, layer, slot, first: index, count: 1 })
  }

  return found
}

function flaggedStretches(plane, bytes, count) {
  if (count === 0) return []
  const words = new Uint32Array(bytes.buffer, bytes.byteOffset, (count * plane.stride) / 4)

  return stretches(plane, count, (index) => {
    const flags = words[(index * plane.stride) / 4 + plane.flags]
    const isPicture = plane.name === "tris" && (flags & MARK_PICTURE) !== 0

    return { layer: layerOf(flags), slot: isPicture ? flags >>> PICTURE_SLOT_SHIFT : null }
  })
}

function openPaper(back) {
  const gl = back.getContext("webgl2", {
    alpha: false,
    antialias: true,
    depth: false,
    stencil: false,
    powerPreference: "low-power",
  })
  if (gl === null) throw Error("This browser cannot draw the house: WebGL 2 is missing.")
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)

  return gl
}

function openClipTable(gl) {
  const texture = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, 2, CLIP_ROWS)
  for (const filter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, filter, gl.NEAREST)

  return {
    texture,
    fill(bytes, count) {
      if (count === 0) return
      const numbers = new Float32Array(bytes.buffer, bytes.byteOffset, count * 8)
      gl.bindTexture(gl.TEXTURE_2D, texture)
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false)
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 2, count, gl.RGBA, gl.FLOAT, numbers)
    },
  }
}

function openBlank(gl) {
  const texture = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([0, 0, 0, 255]))

  return { texture, aspect: 1 }
}

export async function renderer(back, onLost) {
  await loadFamilies()
  const gl = openPaper(back)
  const [quads, tris, strokes, letters] = PLANES.map((plane) => openPlane(gl, plane))
  const clips = openClipTable(gl)
  const atlas = openLetters(gl)
  const blank = openBlank(gl)
  openPictures(gl)
  const lose = (event) => {
    event.preventDefault()
    onLost(Error("The browser took the drawing surface away."))
  }
  back.addEventListener("webglcontextlost", lose)

  function use(plane, width, height, scale) {
    gl.useProgram(plane.program)
    gl.uniform2f(plane.place.view, width, height)
    gl.uniform1f(plane.place.dpr, scale)
    gl.uniform1i(plane.place.clips, 0)
    gl.uniform1i(plane.place.letters, 1)
    gl.uniform1i(plane.place.picture, 2)
  }

  function bind(unit, texture) {
    gl.activeTexture(gl.TEXTURE0 + unit)
    gl.bindTexture(gl.TEXTURE_2D, texture)
  }

  function draw(frame, width, height, scale) {
    const isMoving = frame.wakeup.kind === "now"
    gl.activeTexture(gl.TEXTURE3)
    clips.fill(frame.clips, frame.clipCount)
    const rows = atlas.rowsFor(frame.runs, scale, isMoving)
    quads.fill(frame.quads)
    tris.fill(frame.tris)
    strokes.fill(frame.strokes)
    letters.fill(rows)
    bind(0, clips.texture)
    bind(1, atlas.texture)
    gl.viewport(0, 0, back.width, back.height)
    gl.clear(gl.COLOR_BUFFER_BIT)
    const order = [
      ...flaggedStretches(quads, frame.quads, frame.count),
      ...flaggedStretches(tris, frame.tris, frame.triCount),
      ...flaggedStretches(strokes, frame.strokes, frame.strokeCount),
      ...stretches(letters, frame.runs.length, (index) => ({ layer: frame.runs[index].layer, slot: null })),
    ].sort((a, b) => a.layer - b.layer)
    let current = null
    for (const { plane, slot, first, count } of order) {
      if (plane !== current) use(plane, width, height, scale)
      current = plane
      if (slot !== null) {
        const held = pictureAt(slot)
        if (held === null) continue
        bind(2, held.texture)
        gl.uniform1f(plane.place.pictureAspect, held.aspect)
      } else if (plane === tris) {
        bind(2, blank.texture)
      }
      plane.draw(first, count)
    }

    return false
  }

  return [
    "WebGL2",
    draw,
    () => {
      back.removeEventListener("webglcontextlost", lose)
      gl.getExtension("WEBGL_lose_context")?.loseContext()
    },
  ]
}
