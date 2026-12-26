import { between, outlineX, outlineY, stepsFor, traceBox } from "./contour.js"

export const POINT = 8
const MOST_POINTS = 128

function plane(fromX, fromY, toX, toY, insideX, insideY) {
  const length = Math.hypot(toX - fromX, toY - fromY)
  const x = (fromY - toY) / length
  const y = (toX - fromX) / length
  const away = -(x * fromX + y * fromY)
  const side = x * insideX + y * insideY + away < 0 ? -1 : 1

  return [x * side, y * side, away * side]
}

function cell(points, rim) {
  const xs = points.map(([x]) => x)
  const ys = points.map(([, y]) => y)
  const middleX = xs.reduce((sum, x) => sum + x) / xs.length
  const middleY = ys.reduce((sum, y) => sum + y) / ys.length
  const planes = points.flatMap(([x, y], index) => {
    const [nextX, nextY] = points[(index + 1) % points.length]

    return Math.hypot(nextX - x, nextY - y) < 1e-6 ? [] : [plane(x, y, nextX, nextY, middleX, middleY)]
  })

  return {
    planes: Float64Array.from(planes.flat()),
    rim,
    left: Math.min(...xs),
    top: Math.min(...ys),
    right: Math.max(...xs),
    bottom: Math.max(...ys),
  }
}

function outline(middleX, middleY, count) {
  return Array.from({ length: count }, (_, index) => [middleX + outlineX[index], middleY + outlineY[index]])
}

export function openClip([left, top, width, height], [leftTop, rightTop, rightBottom, leftBottom], scale) {
  const halfW = width / 2
  const halfH = height / 2
  const x = left + halfW
  const y = top + halfH
  const soft = 0.5 / scale
  const radii = [rightBottom, leftBottom, leftTop, rightTop].map((radius) => between(radius, 0, Math.min(halfW, halfH)))
  let cells = null

  function holds(pointX, pointY) {
    const acrossX = Math.abs(pointX - x)
    const downY = Math.abs(pointY - y)
    if (acrossX > halfW - soft || downY > halfH - soft) return false
    const corner = pointY > y ? (pointX > x ? 0 : 1) : pointX > x ? 3 : 2
    const radius = radii[corner]
    const alongX = acrossX - halfW + radius
    const alongY = downY - halfH + radius

    return alongX <= 0 || alongY <= 0 || alongX * alongX + alongY * alongY <= (radius - soft) * (radius - soft)
  }

  function divide() {
    const steps = stepsFor(Math.max(...radii) * scale)
    const inner = outline(x, y, traceBox(halfW, halfH, radii, -soft, steps))
    const outer = outline(x, y, traceBox(halfW, halfH, radii, soft, steps))
    const ring = inner.flatMap((from, index) => {
      const next = (index + 1) % inner.length
      const [to, farTo, farFrom] = [inner[next], outer[next], outer[index]]
      if (Math.hypot(farTo[0] - farFrom[0], farTo[1] - farFrom[1]) < 1e-6) return []
      const middle = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2]

      return [cell([from, to, farTo, farFrom], plane(...farFrom, ...farTo, ...middle))]
    })

    return [cell(inner, null), ...ring]
  }

  return {
    left: x - halfW - soft,
    top: y - halfH - soft,
    right: x + halfW + soft,
    bottom: y + halfH + soft,
    holds,
    holdsBox: (left, top, right, bottom) => holds(left, top) && holds(right, top) && holds(right, bottom) && holds(left, bottom),
    cells: () => (cells ??= divide()),
  }
}

let kept = new Float64Array(MOST_POINTS * POINT)
let spare = new Float64Array(MOST_POINTS * POINT)

function cross(from, to, share, count) {
  for (let field = 0; field < POINT; field++)
    spare[count * POINT + field] = kept[from + field] + (kept[to + field] - kept[from + field]) * share

  return count + 1
}

function cutAt(x, y, away, count) {
  let isWhole = true
  for (let at = 0; at < count * POINT; at += POINT) if (x * kept[at] + y * kept[at + 1] + away < 0) isWhole = false
  if (isWhole) return count
  let left = 0
  for (let index = 0; index < count; index++) {
    const from = index * POINT
    const to = index + 1 === count ? 0 : from + POINT
    const here = x * kept[from] + y * kept[from + 1] + away
    const there = x * kept[to] + y * kept[to + 1] + away
    if (here >= 0) {
      for (let field = 0; field < POINT; field++) spare[left * POINT + field] = kept[from + field]
      left++
    }
    if (here >= 0 !== there >= 0) left = cross(from, to, here / (here - there), left)
  }
  const cut = spare
  spare = kept
  kept = cut

  return left
}

export function cut(triangle, { planes, rim }, scale) {
  kept.set(triangle)
  let count = 3
  for (let at = 0; at < planes.length; at += 3) {
    count = cutAt(planes[at], planes[at + 1], planes[at + 2], count)
    if (count < 3) return null
  }
  if (rim !== null)
    for (let at = 0; at < count * POINT; at += POINT) {
      const cover = between((rim[0] * kept[at] + rim[1] * kept[at + 1] + rim[2]) * scale, 0, 1)
      for (let field = 2; field < 6; field++) kept[at + field] *= cover
    }

  return kept.subarray(0, count * POINT)
}
