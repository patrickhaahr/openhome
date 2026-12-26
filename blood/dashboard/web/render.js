import { loadFamilies, openLetters } from "./letters.js"
import { openMarks } from "./marks.js"
import { NO_CLIP, openMesh, VERTEX_WORDS } from "./mesh.js"
import { openPictures, pictureAt, pictureEdition } from "./pictures.js"
import { openMemory, orderOf, planesOf } from "./planes.js"
import { BRUSHES, FIELDS } from "./shaders.js"

const RUN_STRIDE = 64
const RUN_OVERLAY = 128
const RUN_CLIP_INDEX = 64
const RUN_BANDED = 8
const DUST_SIZE = 128
const SMALLEST_DUST = 0.6
const VERTEX_BYTES = VERTEX_WORDS * 4
const decoder = new TextDecoder()

const AS_PRELOADED = { mode: "no-cors", credentials: "include" }

export async function load(path) {
  const response = await fetch(path, AS_PRELOADED)
  if (!response.ok) throw Error(`${path}: HTTP ${response.status}`)

  return response
}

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
      slot: (align & RUN_CLIP_INDEX) !== 0 ? whole(16) : NO_CLIP,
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
  for (const [index, name] of FIELDS.entries()) gl.bindAttribLocation(program, index, name)
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const logs = gl.getAttachedShaders(program).map((shader) => gl.getShaderInfoLog(shader))
    throw Error(`The picture could not start: ${logs.join(" ")} ${gl.getProgramInfoLog(program)}`)
  }

  return program
}

function openPaper(back) {
  const gl = back.getContext("webgl", { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: "low-power" })
  if (gl === null) throw Error("This browser cannot draw the house: WebGL is missing.")
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)

  return gl
}

function openDust(gl) {
  const dust = crypto.getRandomValues(new Uint8Array(DUST_SIZE * DUST_SIZE))
  gl.activeTexture(gl.TEXTURE1)
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture())
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.LUMINANCE, DUST_SIZE, DUST_SIZE, 0, gl.LUMINANCE, gl.UNSIGNED_BYTE, dust)
  for (const name of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, name, gl.NEAREST)
  gl.activeTexture(gl.TEXTURE0)
}

function openPrograms(gl) {
  return Object.fromEntries(
    Object.entries(BRUSHES).map(([name, brush]) => {
      const program = compile(gl, brush)
      gl.useProgram(program)
      gl.uniform1i(gl.getUniformLocation(program, "dust"), 1)

      return [name, { program, unit: gl.getUniformLocation(program, "unit"), dustUnit: gl.getUniformLocation(program, "dustUnit") }]
    })
  )
}

export async function renderer(back, onLost) {
  await loadFamilies()
  const gl = openPaper(back)
  const programs = openPrograms(gl)
  const atlas = openLetters(gl)
  openDust(gl)
  const [corners, turns] = [gl.createBuffer(), gl.createBuffer()]
  const mesh = openMesh()
  const marks = openMarks(mesh, pictureAt)
  const countStill = openMemory()
  openPictures(gl)
  gl.bindBuffer(gl.ARRAY_BUFFER, corners)
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, turns)
  for (const index of FIELDS.keys()) gl.enableVertexAttribArray(index)
  const lose = (event) => {
    event.preventDefault()
    onLost(Error("The browser took the drawing surface away."))
  }
  back.addEventListener("webglcontextlost", lose)

  function sketch({ plane, from, to }) {
    for (let at = from; at < to; at += plane.size) {
      if (plane.name === "marks") marks.mark(plane.numbers, plane.words, at)
      else if (plane.name === "quads") marks.quad(plane.numbers, plane.words, at)
      else marks.letter(plane.numbers, at, mesh.clipAt(plane.slotAt(at)), atlas)
    }
  }

  function lookFrom(corner) {
    const start = corner * VERTEX_BYTES
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, VERTEX_BYTES, start)
    gl.vertexAttribPointer(1, 4, gl.UNSIGNED_BYTE, true, VERTEX_BYTES, start + 8)
    gl.vertexAttribPointer(2, 2, gl.UNSIGNED_SHORT, false, VERTEX_BYTES, start + 12)
  }

  function paint(batches, width, height, scale) {
    let brush = null
    let base = null
    for (const batch of batches) {
      if (batch.brush !== brush) {
        const { program, unit, dustUnit } = programs[batch.brush]
        gl.useProgram(program)
        gl.uniform2f(unit, 2 / width, 2 / height)
        gl.uniform1f(dustUnit, scale / Math.max(1, scale * SMALLEST_DUST) / DUST_SIZE)
        brush = batch.brush
      }
      if (batch.base !== base) lookFrom(batch.base)
      base = batch.base
      if (batch.texture !== null) gl.bindTexture(gl.TEXTURE_2D, batch.texture)
      gl.drawElements(gl.TRIANGLES, batch.count, gl.UNSIGNED_SHORT, batch.from * 2)
    }
  }

  function draw(frame, width, height, scale) {
    const rows = atlas.rowsFor(frame.runs, scale, frame.wakeup.kind === "now")
    const order = orderOf(planesOf(frame, rows))
    const { still, isAllStill } = countStill(order, frame.clips, [width, height, scale, atlas.edition(), pictureEdition()].join())
    if (isAllStill) return false
    mesh.begin(still, { width, height }, scale, new Float32Array(frame.clips.buffer, frame.clips.byteOffset, frame.clips.byteLength / 4))
    marks.begin(scale)
    for (const stretch of order.slice(still)) {
      mesh.startStretch()
      sketch(stretch)
    }
    const { batches, corners: points, turns: triangles } = mesh.drawn()
    gl.bufferData(gl.ARRAY_BUFFER, points, gl.DYNAMIC_DRAW)
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, triangles, gl.DYNAMIC_DRAW)
    gl.viewport(0, 0, back.width, back.height)
    gl.clear(gl.COLOR_BUFFER_BIT)
    paint(batches, width, height, scale)

    return false
  }

  return [
    "WebGL",
    draw,
    () => {
      back.removeEventListener("webglcontextlost", lose)
      gl.getExtension("WEBGL_lose_context")?.loseContext()
    },
  ]
}
