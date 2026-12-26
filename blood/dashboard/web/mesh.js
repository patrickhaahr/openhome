import { cut, openClip, POINT } from "./clip.js"
import { packed } from "./ink.js"

export const VERTEX_WORDS = 4
export const NO_CLIP = 0xffffffff
export const WHOLE_SPOT = 32768

const CLIP_WORDS = 8
const MOST_CORNERS = 65536
const SPARE_CORNERS = 16384
const ROOM_FOR_A_SHAPE = 4096
const TURNS_PER_CORNER = 6
const OPEN = { left: -Infinity, top: -Infinity, right: Infinity, bottom: Infinity, holdsBox: () => true }

export function openMesh() {
  let numbers = new Float32Array(1 << 17)
  let words = new Uint32Array(numbers.buffer)
  let turns = new Uint16Array(1 << 17)
  let corners = 0
  let turned = 0
  let batches = []
  let stretches = []
  let clips = []
  let clipNumbers = null
  let sheet = null
  let scale = 1
  let whole = new Uint16Array(ROOM_FOR_A_SHAPE)
  const held = new Uint8Array(ROOM_FOR_A_SHAPE)
  const triangle = new Float64Array(3 * POINT)

  function begin(still, size, pixels, numbersOfClips) {
    if (still < stretches.length) {
      const start = stretches[still]
      corners = start.corners
      turned = start.turned
      batches = start.batches.map((batch) => ({ ...batch }))
      stretches.length = still
    }
    clips = []
    clipNumbers = numbersOfClips
    scale = pixels
    sheet = size
  }

  function startStretch() {
    stretches.push({ corners, turned, batches: batches.map((batch) => ({ ...batch })) })
  }

  function makeRoom() {
    if ((corners + ROOM_FOR_A_SHAPE) * VERTEX_WORDS > numbers.length) {
      const wider = new Float32Array(numbers.length * 2)
      wider.set(numbers)
      numbers = wider
      words = new Uint32Array(numbers.buffer)
    }
    if (turned + ROOM_FOR_A_SHAPE * TURNS_PER_CORNER > turns.length) {
      const longer = new Uint16Array(turns.length * 2)
      longer.set(turns)
      turns = longer
    }
  }

  function take(brush, texture = null) {
    makeRoom()
    const last = batches.at(-1)
    if (last?.brush === brush && last.texture === texture && corners - last.base < MOST_CORNERS - SPARE_CORNERS) return
    batches.push({ brush, texture, base: corners, from: turned, count: 0 })
  }

  function point(x, y, ink, spot = 0) {
    const at = corners * VERTEX_WORDS
    numbers[at] = x
    numbers[at + 1] = y
    words[at + 2] = ink
    words[at + 3] = spot
    corners++
  }

  function turn(a, b, c) {
    turns[turned] = a
    turns[turned + 1] = b
    turns[turned + 2] = c
    turned += 3
  }

  function join(near, far, count) {
    for (let index = 0; index + 1 < count; index++) {
      turn(near + index, near + index + 1, far + index)
      turn(near + index + 1, far + index + 1, far + index)
    }
  }

  function clipAt(slot) {
    if (slot === NO_CLIP) return OPEN

    return (clips[slot] ??= clipOf(slot * CLIP_WORDS))
  }

  const clipOf = (at) => boxed(clipNumbers.subarray(at, at + 4), clipNumbers.subarray(at + 4, at + CLIP_WORDS))

  const boxed = (box, radii) => (box.some((number) => number !== 0) ? openClip(box, radii, scale) : OPEN)

  function isAway(clip, left, top, right, bottom) {
    return (
      left > Math.min(sheet.width, clip.right) ||
      top > Math.min(sheet.height, clip.bottom) ||
      right < Math.max(0, clip.left) ||
      bottom < Math.max(0, clip.top)
    )
  }

  function read(corner, at) {
    const from = corner * VERTEX_WORDS
    const ink = words[from + 2]
    const spot = words[from + 3]
    triangle[at] = numbers[from]
    triangle[at + 1] = numbers[from + 1]
    triangle[at + 2] = ink & 255
    triangle[at + 3] = (ink >>> 8) & 255
    triangle[at + 4] = (ink >>> 16) & 255
    triangle[at + 5] = ink >>> 24
    triangle[at + 6] = spot & 65535
    triangle[at + 7] = spot >>> 16
  }

  function lay(polygon, base) {
    const start = corners - base
    const count = polygon.length / POINT
    for (let at = 0; at < polygon.length; at += POINT)
      point(
        polygon[at],
        polygon[at + 1],
        packed(polygon[at + 2], polygon[at + 3], polygon[at + 4], polygon[at + 5]),
        (polygon[at + 6] + 0.5) | ((polygon[at + 7] + 0.5) << 16)
      )
    for (let index = 2; index < count; index++) turn(start, start + index - 1, start + index)
  }

  function divide(clip, base) {
    const left = Math.min(triangle[0], triangle[POINT], triangle[2 * POINT])
    const right = Math.max(triangle[0], triangle[POINT], triangle[2 * POINT])
    const top = Math.min(triangle[1], triangle[POINT + 1], triangle[2 * POINT + 1])
    const bottom = Math.max(triangle[1], triangle[POINT + 1], triangle[2 * POINT + 1])
    if (left > clip.right || right < clip.left || top > clip.bottom || bottom < clip.top) return
    for (const cell of clip.cells()) {
      if (cell.left > right || cell.right < left || cell.top > bottom || cell.bottom < top) continue
      const polygon = cut(triangle, cell, scale)
      if (polygon !== null) lay(polygon, base)
    }
  }

  function confine(clip, from, first, base) {
    for (let corner = first; corner < corners; corner++)
      held[corner - first] = clip.holds(numbers[corner * VERTEX_WORDS], numbers[corner * VERTEX_WORDS + 1]) ? 1 : 0
    const count = turned - from
    if (count > whole.length) whole = new Uint16Array(count * 2)
    for (let at = 0; at < count; at++) whole[at] = turns[from + at]
    turned = from
    const shift = base - first
    for (let at = 0; at < count; at += 3) {
      const [a, b, c] = [whole[at], whole[at + 1], whole[at + 2]]
      if (held[a + shift] + held[b + shift] + held[c + shift] === 3) {
        turn(a, b, c)
        continue
      }
      makeRoom()
      read(base + a, 0)
      read(base + b, POINT)
      read(base + c, 2 * POINT)
      divide(clip, base)
    }
  }

  function draw(brush, texture, clip, { left, top, right, bottom }, shape) {
    if (isAway(clip, left, top, right, bottom)) return
    take(brush, texture)
    const batch = batches.at(-1)
    const [from, first] = [turned, corners]
    shape(first - batch.base)
    if (!clip.holdsBox(left, top, right, bottom)) confine(clip, from, first, batch.base)
    batch.count = turned - batch.from
  }

  return {
    begin,
    startStretch,
    draw,
    point,
    turn,
    join,
    clipAt,
    boxed,
    drawn: () => ({ batches, corners: numbers.subarray(0, corners * VERTEX_WORDS), turns: turns.subarray(0, turned) }),
  }
}
