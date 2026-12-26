const SAGITTA = 1.4
const MOST_STEPS = 24
const SIDES = [
  [1, 1],
  [-1, 1],
  [-1, -1],
  [1, -1],
]
const arcs = new Map()
const rounds = new Map()

export const between = (value, low, high) => Math.min(Math.max(value, low), high)

export const outlineX = new Float64Array(4 * (MOST_STEPS + 1))
export const outlineY = new Float64Array(4 * (MOST_STEPS + 1))

function arcOf(steps) {
  const known = arcs.get(steps)
  if (known) return known
  const angles = Array.from({ length: 4 * (steps + 1) }, (_, index) => {
    const corner = Math.floor(index / (steps + 1))

    return ((corner + (steps === 0 ? 0.5 : (index % (steps + 1)) / steps)) * Math.PI) / 2
  })
  const arc = { cos: Float64Array.from(angles, Math.cos), sin: Float64Array.from(angles, Math.sin) }
  arcs.set(steps, arc)

  return arc
}

function roundOf(count) {
  const known = rounds.get(count)
  if (known) return known
  const angles = Array.from({ length: count }, (_, index) => (index * 2 * Math.PI) / count)
  const round = { cos: Float64Array.from(angles, Math.cos), sin: Float64Array.from(angles, Math.sin) }
  rounds.set(count, round)

  return round
}

export const stepsFor = (radius, coarseness = 1) =>
  radius <= 0 ? 0 : Math.min(Math.ceil((SAGITTA / coarseness) * Math.sqrt(radius)), MOST_STEPS)

export function traceBox(halfW, halfH, radii, offset, steps) {
  const { cos, sin } = arcOf(steps)
  let index = 0
  for (let corner = 0; corner < 4; corner++) {
    const [sideX, sideY] = SIDES[corner]
    const radius = radii[corner]
    const reach = radius + offset
    const x = sideX * (halfW - radius)
    const y = sideY * (halfH - radius)
    for (let step = 0; step <= steps; step++, index++) {
      const isRound = reach > 0 && radius > 0
      outlineX[index] = x + (isRound ? cos[index] : sideX) * reach
      outlineY[index] = y + (isRound ? sin[index] : sideY) * reach
    }
  }

  return index
}

export function traceRound(halfW, halfH, offset, steps) {
  const { cos, sin } = roundOf(4 * steps)
  const across = Math.max(halfW + offset, 0)
  const down = Math.max(halfH + offset, 0)
  for (let index = 0; index < cos.length; index++) {
    outlineX[index] = cos[index] * across
    outlineY[index] = sin[index] * down
  }

  return cos.length
}
