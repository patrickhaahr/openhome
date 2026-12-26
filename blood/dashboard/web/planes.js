import { LETTER_NUMBERS } from "./letters.js"
import { MARK_WORDS, QUAD_WORDS } from "./marks.js"
import { NO_CLIP } from "./mesh.js"

const OVERLAY = 4
const QUAD_CLIP_SLOT = 32
const CLIP_WORDS = 8

const layerOf = (flags) => ((flags & OVERLAY) !== 0 ? 256 : 0) + ((flags >> 8) & 255)

function planeOf(name, bytes, size, layerAt, slotAt) {
  const words = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4)
  const numbers = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4)

  return { name, words, numbers, size, layerAt: (index) => layerAt(words, index), slotAt: (at) => slotAt(words, numbers, at) }
}

export const planesOf = (frame, rows) => [
  planeOf(
    "quads",
    frame.quads,
    QUAD_WORDS,
    (words, index) => layerOf(words[index * QUAD_WORDS + 9]),
    (words, _, at) => ((words[at + 9] & QUAD_CLIP_SLOT) !== 0 ? words[at + 9] >>> 16 : NO_CLIP)
  ),
  planeOf(
    "marks",
    frame.tris,
    MARK_WORDS,
    (words, index) => layerOf(words[index * MARK_WORDS + 13]),
    (words, _, at) => words[at + 12]
  ),
  planeOf(
    "letters",
    rows,
    LETTER_NUMBERS,
    (_, index) => frame.runs[index].layer,
    (_, numbers, at) => numbers[at + 16] >>> 0
  ),
]

function stretchesOf(plane) {
  const found = []
  for (let index = 0; index < plane.words.length / plane.size; index++) {
    const layer = plane.layerAt(index)
    const last = found.at(-1)
    if (last?.layer === layer) last.to += plane.size
    else found.push({ plane, layer, from: index * plane.size, to: (index + 1) * plane.size })
  }

  return found
}

export const orderOf = (planes) => planes.flatMap(stretchesOf).sort((one, other) => one.layer - other.layer)

function firstDifference(words, others) {
  const shared = Math.min(words.length, others.length)
  let index = 0
  while (index < shared && words[index] === others[index]) index++

  return index
}

export function openMemory() {
  let order = []
  let clips = new Uint32Array()
  let setting = ""

  function isStill({ plane, from, to }, index, changedClip) {
    const old = order[index]
    if (old?.name !== plane.name || old.words.length !== to - from) return false
    for (let at = from; at < to; at++) if (plane.words[at] !== old.words[at - from]) return false
    if (changedClip === Infinity) return true
    for (let at = from; at < to; at += plane.size) if (plane.slotAt(at) !== NO_CLIP && plane.slotAt(at) >= changedClip) return false

    return true
  }

  return function countStill(next, clipBytes, nextSetting) {
    const nextClips = new Uint32Array(clipBytes.buffer, clipBytes.byteOffset, clipBytes.byteLength / 4)
    const difference = firstDifference(nextClips, clips)
    const isSameClips = difference === clips.length && difference === nextClips.length
    const changedClip = isSameClips ? Infinity : Math.floor(difference / CLIP_WORDS)
    let still = 0
    if (nextSetting === setting) while (still < next.length && isStill(next[still], still, changedClip)) still++
    const isAllStill = still === next.length && still === order.length
    if (!isAllStill) {
      order = next.map(({ plane, from, to }, index) =>
        index < still ? order[index] : { name: plane.name, words: plane.words.slice(from, to) }
      )
      clips = nextClips.slice()
      setting = nextSetting
    }

    return { still, isAllStill }
  }
}
