const STEPS = Float64Array.from({ length: 64 }, (_, top) => (top & 32 ? -1 : 1) * 2 ** (Math.max(top & 31, 1) - 25))
const LEADS = Uint16Array.from({ length: 64 }, (_, top) => ((top & 31) === 0 ? 0 : 1024))
const TONES_PER_STEP = 256
const DARKEST_STEP = -12
const float = new Float32Array(1)
const bits = new Uint32Array(float.buffer)
const FIRST_TONE = (127 + DARKEST_STEP) * TONES_PER_STEP
const TONES = Float32Array.from({ length: -DARKEST_STEP * TONES_PER_STEP }, (_, index) => {
  bits[0] = ((FIRST_TONE + index) << 15) | (1 << 14)
  const light = float[0]

  return light <= 0.0031308 ? light * 12.92 : 1.055 * light ** (1 / 2.4) - 0.055
})

const half = (code) => STEPS[code >>> 10] * (LEADS[code >>> 10] + (code & 1023))

export const lowHalf = (word) => half(word & 65535)
export const highHalf = (word) => half(word >>> 16)

function shown(light) {
  float[0] = light
  if (float[0] >= 1) return 1
  const tone = (bits[0] >>> 15) - FIRST_TONE

  return tone < 0 ? Math.max(light, 0) * 12.92 : TONES[tone]
}

export const openInk = () => ({ low: 0, high: 0, isLight: false, r: 0, g: 0, b: 0, a: 0 })

export function dip(ink, low, high, isLight = false) {
  if (ink.low === low && ink.high === high && ink.isLight === isLight) return
  const cover = highHalf(high)
  const share = cover > 0 ? 1 / cover : 1
  ink.low = low
  ink.high = high
  ink.isLight = isLight
  ink.r = shown(lowHalf(low) * share) * cover * 255
  ink.g = shown(highHalf(low) * share) * cover * 255
  ink.b = shown(lowHalf(high) * share) * cover * 255
  ink.a = isLight ? 0 : cover * 255
}

export const packed = (r, g, b, a) => (r + 0.5) | ((g + 0.5) << 8) | ((b + 0.5) << 16) | ((a + 0.5) << 24)

export const inkOf = ({ r, g, b, a }, cover) => packed(r * cover, g * cover, b * cover, a * cover)

export function mixed(from, to, share, cover) {
  const rest = (1 - share) * cover
  const part = share * cover

  return packed(from.r * rest + to.r * part, from.g * rest + to.g * part, from.b * rest + to.b * part, from.a * rest + to.a * part)
}
