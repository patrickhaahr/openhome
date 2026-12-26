import { between, outlineX, outlineY, stepsFor, traceBox, traceRound } from "./contour.js"
import { dip, highHalf, inkOf, lowHalf, mixed, openInk, packed } from "./ink.js"
import { WHOLE_SPOT } from "./mesh.js"

export const MARK_WORDS = 16
export const QUAD_WORDS = 20

const WEDGE = 0
const PLANK = 1
const ROUND = 3
const SOFT = 1 << 18
const LIGHT = 1 << 19
const GRAIN = 1 << 20
const PICTURE = 1 << 21
const NEGATIVE = 1 << 22
const PICTURE_SLOT_SHIFT = 24
const SOFT_SIDES_SHIFT = 24
const SOFT_ENDS_SHIFT = 26

const QUAD_OWN_FIELD = 64
const QUAD_CLIP_SLOT = 32
const QUAD_CLIP_SHIFT = 16
const SHADOW_REACH = 1.6
const SHADE_LEVELS = 8
const MOST_HAZE_LEVELS = 10
const LEAST_HAZE_STEPS = 2
const SOFT_COARSENESS = 3
const LEAST_WEDGE_COVER = 0.5
const NOTHING = 0
const SQUARE = [0, 0, 0, 0]

const smooth = (share) => share * share * (3 - 2 * share)
const spotOf = (across, down) => (between(across, 0, 1) * WHOLE_SPOT) | ((between(down, 0, 1) * WHOLE_SPOT) << 16)
const distance = ([fromX, fromY], [toX, toY]) => Math.hypot(toX - fromX, toY - fromY)
const coverOfHalf = (pixels) => (pixels >= 0.5 ? 1 : (4 * pixels) / (2 * pixels + 1))

const HARD = [
  { end: 0, side: 0 },
  { end: 1, side: 0 },
]
const [SOFT_FROM, SOFT_TO] = [0, 1].map((end) => [-1, 1].map((side) => ({ end, side })))
const CUTS = [HARD, [...SOFT_FROM, HARD[1]], [HARD[0], ...SOFT_TO], [...SOFT_FROM, ...SOFT_TO]]

function viewOf({ aspect }, shape) {
  return aspect > shape ? { across: (0.5 * shape) / aspect, down: 0.5 } : { across: 0.5, down: (0.5 * aspect) / shape }
}

export function openMarks(mesh, pictureAt) {
  const { point, turn, join } = mesh
  const [first, second, third] = [openInk(), openInk(), openInk()]
  const bounds = { left: 0, top: 0, right: 0, bottom: 0 }
  const box = {
    x: 0,
    y: 0,
    rightX: 1,
    rightY: 0,
    downX: 0,
    downY: 1,
    halfW: 0,
    halfH: 0,
    radii: [0, 0, 0, 0],
    isRound: false,
    isFlat: true,
    view: null,
  }
  const [sizes, offsets, covers] = [[], [], []]
  const [a, b, c, d] = [
    [0, 0],
    [0, 0],
    [0, 0],
    [0, 0],
  ]
  let soft = 0.5
  let scale = 1

  function begin(pixels) {
    scale = pixels
    soft = 0.5 / pixels
  }

  function bound(points) {
    bounds.left = Infinity
    bounds.top = Infinity
    bounds.right = -Infinity
    bounds.bottom = -Infinity
    for (const [x, y] of points) {
      bounds.left = Math.min(bounds.left, x - 1)
      bounds.top = Math.min(bounds.top, y - 1)
      bounds.right = Math.max(bounds.right, x + 1)
      bounds.bottom = Math.max(bounds.bottom, y + 1)
    }

    return bounds
  }

  function addLevel(size, offset, cover) {
    sizes.push(size)
    offsets.push(offset)
    covers.push(cover)
  }

  function addEdge() {
    const inset = Math.min(soft, box.halfW, box.halfH)
    addLevel(1, -inset, 0.5 + inset * scale)
    addLevel(1, soft, 0)
  }

  function addShade(from, to) {
    const deepest = -Math.min(box.halfW, box.halfH)
    for (let index = 0; index <= SHADE_LEVELS; index++) {
      const step = (to - from) / SHADE_LEVELS
      const offset = Math.max(from + index * step, deepest)
      if (from + (index + 1) * step > deepest) addLevel(1, offset, 1 - smooth((offset - from) / (to - from)))
    }
  }

  function addHaze(radius) {
    const count = Math.min(3 + Math.ceil(Math.sqrt(radius) / 2), MOST_HAZE_LEVELS)
    for (let index = 0; index <= count; index++) addLevel(index / count, 0, (1 - (index / count) ** 2) ** 2)
  }

  function trace(size, offset, cover, steps) {
    const { x, y, rightX, rightY, downX, downY, halfW, halfH, radii, isRound, isFlat, view } = box
    const count = isRound ? traceRound(halfW * size, halfH * size, offset, steps) : traceBox(halfW, halfH, radii, offset, steps)
    const flat = inkOf(first, cover)
    for (let index = 0; index < count; index++) {
      const across = outlineX[index]
      const down = outlineY[index]
      const share = isRound ? size : between((down / halfH) * 0.5 + 0.5, 0, 1)
      const ink = isFlat ? flat : mixed(first, second, share, cover)
      const spot = view === null ? 0 : spotOf((across / halfW) * view.across + 0.5, (down / halfH) * view.down + 0.5)
      point(x + across * rightX + down * downX, y + across * rightY + down * downY, ink, spot)
    }

    return count
  }

  function spread(start, steps, isFilled) {
    let near = start
    for (let level = 0; level < sizes.length; level++) {
      const count = trace(sizes[level], offsets[level], covers[level], steps)
      if (level === 0) {
        if (isFilled) for (let corner = 2; corner < count; corner++) turn(near, near + corner - 1, near + corner)
        continue
      }
      join(near, near + count, count)
      turn(near + count - 1, near, near + 2 * count - 1)
      turn(near, near + count, near + 2 * count - 1)
      near += count
    }
    sizes.length = offsets.length = covers.length = 0
  }

  function drawRound(start, isSoft, hole) {
    const radius = Math.max(box.halfW, box.halfH) * scale
    if (isSoft) {
      addHaze(radius)
      return spread(start, Math.max(stepsFor(radius, SOFT_COARSENESS), LEAST_HAZE_STEPS), false)
    }
    if (hole > 0) {
      addLevel(hole, -soft, 0)
      addLevel(hole, soft, 1)
    } else if (!box.isFlat) addLevel(0, 0, 1)
    addEdge()
    spread(start, stepsFor(radius + 0.5), hole === 0)
  }

  function drawBox(start, radius, blur) {
    box.radii.fill(radius)
    if (blur > 0) addShade(-blur, blur)
    else addEdge()
    spread(start, stepsFor((radius + blur) * scale, blur > 0 ? SOFT_COARSENESS : 1), true)
  }

  function place(numbers, at, blur) {
    const [x, y] = [numbers[at], numbers[at + 1]]
    const [bx, by, cx, cy] = [(numbers[at + 2] - x) / 4, (numbers[at + 3] - y) / 4, (numbers[at + 4] - x) / 4, (numbers[at + 5] - y) / 4]
    const [reachX, reachY] = [box.halfW + 1 + blur, box.halfH + 1 + blur]
    const [wide, tall] = [Math.abs(bx) + Math.abs(cx), Math.abs(by) + Math.abs(cy)]
    box.x = x + bx + cx
    box.y = y + by + cy
    box.rightX = bx / reachX
    box.rightY = by / reachX
    box.downX = cx / reachY
    box.downY = cy / reachY
    bounds.left = box.x - wide
    bounds.top = box.y - tall
    bounds.right = box.x + wide
    bounds.bottom = box.y + tall
  }

  function stamp(numbers, words, at, flags, clip) {
    box.halfW = lowHalf(words[at + 14])
    box.halfH = highHalf(words[at + 14])
    const inside = lowHalf(words[at + 15])
    const blur = highHalf(words[at + 15])
    place(numbers, at, blur)
    box.isRound = ((flags >>> 16) & 3) === ROUND
    box.isFlat = first.low === second.low && first.high === second.high
    const held = (flags & PICTURE) !== 0 ? pictureAt(flags >>> PICTURE_SLOT_SHIFT) : null
    if ((flags & PICTURE) !== 0 && held === null) return
    box.view = held && viewOf(held, box.halfW / box.halfH)
    mesh.draw(brushOf(flags), held?.texture ?? null, clip, bounds, (start) => {
      if (box.isRound) drawRound(start, (flags & SOFT) !== 0, inside)
      else drawBox(start, inside, blur)
    })
  }

  function brushOf(flags) {
    if ((flags & PICTURE) !== 0) return (flags & NEGATIVE) !== 0 ? "negative" : "picture"

    return (flags & GRAIN) !== 0 ? "grain" : "ink"
  }

  function inset([x, y], outX, outY) {
    const deep = ((x - a[0]) * outX + (y - a[1]) * outY) / (outX * outX + outY * outY || 1)

    return between(deep, 0, soft)
  }

  function wedge(words, at, brush, clip) {
    const [bx, by, cx, cy] = [lowHalf(words[at + 14]), highHalf(words[at + 14]), lowHalf(words[at + 15]), highHalf(words[at + 15])]
    mesh.draw(brush, null, clip, bound([a, b, c]), (start) => {
      const [insetB, insetC] = [inset(b, bx, by), inset(c, cx, cy)]
      point(a[0], a[1], inkOf(first, 1))
      point(b[0] - bx * insetB, b[1] - by * insetB, inkOf(second, Math.max(coverOfHalf(insetB * scale), LEAST_WEDGE_COVER)))
      point(c[0] - cx * insetC, c[1] - cy * insetC, inkOf(third, Math.max(coverOfHalf(insetC * scale), LEAST_WEDGE_COVER)))
      point(b[0] + bx * soft, b[1] + by * soft, NOTHING)
      point(c[0] + cx * soft, c[1] + cy * soft, NOTHING)
      turn(start, start + 1, start + 2)
      turn(start + 1, start + 3, start + 2)
      turn(start + 3, start + 4, start + 2)
    })
  }

  function shareAt({ end, side }, length) {
    const isOutside = (end === 0) === side < 0

    return side === 0 ? end : end + (side * (isOutside ? soft : Math.min(soft, length / 2))) / Math.max(length, 1e-4)
  }

  function coverAt({ end, side }, length) {
    if (side === 0) return 1

    return (end === 0) === side < 0 ? 0 : coverOfHalf((length / 2) * scale)
  }

  function lattice(start, columns, rows) {
    const [near, far] = [distance(a, b), distance(c, d)]
    const [left, right] = [distance(a, c), distance(b, d)]
    for (const row of rows)
      for (const column of columns) {
        const [across, down] = [row.end === 0 ? near : far, column.end === 0 ? left : right]
        const [u, v] = [shareAt(column, across), shareAt(row, down)]
        const cover = coverAt(column, across) * coverAt(row, down)
        const x = (a[0] * (1 - u) + b[0] * u) * (1 - v) + (c[0] * (1 - u) + d[0] * u) * v
        const y = (a[1] * (1 - u) + b[1] * u) * (1 - v) + (c[1] * (1 - u) + d[1] * u) * v
        point(x, y, mixed(first, third, between(v, 0, 1), cover))
      }
    for (let row = 1; row < rows.length; row++) join(start + (row - 1) * columns.length, start + row * columns.length, columns.length)
  }

  function plank(numbers, at, flags, brush, clip) {
    d[0] = a[0] + numbers[at + 14]
    d[1] = a[1] + numbers[at + 15]
    mesh.draw(brush, null, clip, bound([a, b, c, d]), (start) =>
      lattice(start, CUTS[(flags >>> SOFT_SIDES_SHIFT) & 3], CUTS[(flags >>> SOFT_ENDS_SHIFT) & 3])
    )
  }

  function mark(numbers, words, at) {
    const flags = words[at + 13]
    const kind = (flags >>> 16) & 3
    const clip = mesh.clipAt(words[at + 12])
    const isLight = (flags & LIGHT) !== 0
    dip(first, words[at + 6], words[at + 7], isLight)
    dip(second, words[at + 8], words[at + 9], isLight)
    dip(third, words[at + 10], words[at + 11], isLight)
    if (kind > PLANK) return stamp(numbers, words, at, flags, clip)
    for (const [index, corner] of [a, b, c].entries()) {
      corner[0] = numbers[at + index * 2]
      corner[1] = numbers[at + index * 2 + 1]
    }
    if (kind === WEDGE) wedge(words, at, brushOf(flags), clip)
    else plank(numbers, at, flags, brushOf(flags), clip)
  }

  function lay(words, at) {
    dip(first, words[at], words[at + 1])
    box.isFlat = true
    box.isRound = false
    box.view = null
  }

  function around(reach, down = 0) {
    bounds.left = box.x - box.halfW - reach
    bounds.top = box.y - box.halfH - reach
    bounds.right = box.x + box.halfW + reach
    bounds.bottom = box.y + box.halfH + reach + down

    return bounds
  }

  function drawShadow(words, at, clip, isHidden) {
    const [reach, down, alpha] = [lowHalf(words[at + 18]), highHalf(words[at + 18]), highHalf(words[at + 19])]
    if (reach <= 0.01 || alpha <= 0.001) return
    const radii = box.radii.map((radius) => Math.max(radius, Math.min(reach, box.halfW, box.halfH)))
    const face = { y: box.y, radii: box.radii }
    Object.assign(box, { y: box.y + down, radii })
    Object.assign(first, { low: null, r: 0, g: 0, b: 0, a: alpha * 255 })
    mesh.draw("ink", null, clip, around(reach * SHADOW_REACH), (start) => {
      addShade(-reach, reach * SHADOW_REACH)
      spread(start, stepsFor(Math.max(...radii) * scale, SOFT_COARSENESS), !isHidden)
    })
    Object.assign(box, face)
  }

  function drawPane(clip, width, steps) {
    mesh.draw("ink", null, clip, around(1), (start) => {
      const inset = Math.min(soft, box.halfW, box.halfH)
      addLevel(1, -width / 2 - inset, 0.5 + inset * scale)
      addLevel(1, soft - width / 2, 0)
      spread(start, steps, true)
    })
  }

  function drawRim(clip, width, steps) {
    mesh.draw("ink", null, clip, around(1), (start) => {
      const cover = Math.min(width * scale, 1)
      addLevel(1, -width - soft, 0)
      addLevel(1, Math.min(soft - width, -soft), cover)
      addLevel(1, Math.max(soft - width, -soft), cover)
      addLevel(1, soft, 0)
      spread(start, steps, false)
    })
  }

  function quad(numbers, words, at) {
    const flags = words[at + 9]
    if ((flags & QUAD_OWN_FIELD) !== 0) return
    const clip =
      (flags & QUAD_CLIP_SLOT) !== 0 ? mesh.clipAt(flags >>> QUAD_CLIP_SHIFT) : mesh.boxed(numbers.subarray(at + 4, at + 8), SQUARE)
    const [halfW, halfH] = [numbers[at + 2] / 2, numbers[at + 3] / 2]
    const corners = [lowHalf(words[at + 11]), highHalf(words[at + 11]), lowHalf(words[at + 10]), highHalf(words[at + 10])]
    const radii = corners.map((radius) => between(radius, 0, Math.min(halfW, halfH)))
    const width = lowHalf(words[at + 12])
    const steps = stepsFor(Math.max(...radii) * scale)
    Object.assign(box, {
      x: numbers[at] + halfW,
      y: numbers[at + 1] + halfH,
      rightX: 1,
      rightY: 0,
      downX: 0,
      downY: 1,
      halfW,
      halfH,
      radii,
    })
    lay(words, at + 14)
    const isHiding = first.a > 254
    drawShadow(words, at, clip, isHiding)
    lay(words, at + 14)
    if (first.a > 0) drawPane(clip, width, steps)
    lay(words, at + 16)
    if (width > 0.01) drawRim(clip, width, steps)
  }

  function letter(rows, at, clip, { masks, coloured }) {
    const [x, y, w, h, fromX, fromY, toX, toY, red, green, blue, alpha, middleX, middleY, angle, isMask] = rows.subarray(at, at + 16)
    if (w === 0) return
    const [cos, sin] = [Math.cos(angle), Math.sin(angle)]
    const ink =
      isMask === 1 ? packed(red * 255, green * 255, blue * 255, alpha * 255) : packed(alpha * 255, alpha * 255, alpha * 255, alpha * 255)
    const corners = [
      [x, y],
      [x + w, y],
      [x + w, y + h],
      [x, y + h],
    ].map(([left, top]) => [
      middleX + (left - middleX) * cos - (top - middleY) * sin,
      middleY + (left - middleX) * sin + (top - middleY) * cos,
    ])
    const spots = [fromX | (fromY << 16), toX | (fromY << 16), toX | (toY << 16), fromX | (toY << 16)]
    mesh.draw(isMask === 1 ? "letters" : "picture", (isMask === 1 ? masks : coloured)(), clip, bound(corners), (start) => {
      for (const [index, [left, top]] of corners.entries()) point(left, top, ink, spots[index])
      turn(start, start + 1, start + 2)
      turn(start, start + 2, start + 3)
    })
  }

  return { begin, mark, quad, letter }
}
