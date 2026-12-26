import { openGlide } from "./glide.js"
import { start } from "./host.js"
import { showPictures, whenShown } from "./pictures.js"

const LETTERBOX_BYTES = 65536
const PATIENCE_MS = 45_000
const CLOCK_MS = 60_000
const READING_MS = 1000
const REOPEN_MS = 5000
const KEPT = "openhome"
const OUTSIDE = { clientX: -1, clientY: -1, pointerId: 0 }
const SECRET = /(code|token)$/
const TOUCHES = {
  pointermove: 0,
  wheel: 0,
  pointerdown: 1,
  keydown: 1,
  pointerup: 2,
  pointercancel: 2,
  keyup: 2,
  mousedown: 3,
  click: 3,
  contextmenu: 3,
}
const REPEATED = 3
const KEYS = ["Tab", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Enter"]
const WRITING_KEYS = ["Tab", "Enter"]

const encoder = new TextEncoder()
const decoder = new TextDecoder()
const instantiate = WebAssembly.instantiate

const template = document.querySelector("template")
template.replaceWith(template.content)
const surface = document.querySelector("#surface")
const access = document.querySelector("#access")
const error = document.querySelector("#error")
const story = document.querySelector("#story")
const isTouched = matchMedia("(pointer: coarse)")

let house
let pointer = OUTSIDE
let announce = () => false

for (const id of ["labels", "overlay", "overlay-labels"]) {
  const spare = { get: () => 1, set() {} }
  Object.defineProperties(document.getElementById(id), {
    width: spare,
    height: spare,
  })
}

WebAssembly.instantiate = async (bytes, imports) => {
  const { module, instance } = await instantiate(bytes, imports)
  const wasm = instance.exports

  const exports = {
    ...wasm,
    open_surface(width, height, isReduced) {
      const handle = wasm.open_surface(width, height, isReduced || isWeak())
      house = { wasm, handle, letterbox: letterboxOf(wasm, LETTERBOX_BYTES) }

      return handle
    },
    step_surface(...event) {
      queueMicrotask(deliver)

      return wasm.step_surface(...event)
    },
  }

  return { module, instance: { exports } }
}

function isWeak() {
  const graphics = document.createElement("canvas").getContext("webgl2")
  graphics?.getExtension("WEBGL_lose_context")?.loseContext()

  return graphics === null
}

function letterboxOf(wasm, size) {
  return { at: wasm.blood_alloc(size, 16), size }
}

function readLetter(read) {
  const { wasm, handle, letterbox } = house
  const length = read(handle, letterbox.at, letterbox.size)
  if (length === 0) return null
  if (length <= letterbox.size)
    return JSON.parse(
      decoder.decode(new Uint8Array(wasm.memory.buffer, letterbox.at, length))
    )
  wasm.blood_free(letterbox.at, letterbox.size)
  house.letterbox = letterboxOf(wasm, length)

  return readLetter(read)
}

function wake() {
  surface.dispatchEvent(
    new PointerEvent("pointermove", { ...pointer, isPrimary: true })
  )
}

function withBytes(bytes, use) {
  const { wasm } = house
  const room = Math.max(bytes.length, 1)
  const at = wasm.blood_alloc(room, 16)
  new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes)
  const result = use(at, bytes.length)
  wasm.blood_free(at, room)

  return result
}

function nowNs() {
  return BigInt(Math.round(performance.now() * 1e6))
}

function feel(event) {
  if (!event.isTrusted) return
  const { wasm, handle } = house
  const touch = event.repeat ? REPEATED : TOUCHES[event.type]
  if (!wasm.feel_surface(handle, nowNs(), touch)) return
  if (event.cancelable) event.preventDefault()
  event.stopImmediatePropagation()
  wake()
}

function pressKey(event) {
  const { defaultPrevented, isComposing, altKey, ctrlKey, metaKey } = event
  if (defaultPrevented || isComposing || altKey || ctrlKey || metaKey) return
  const key = KEYS.indexOf(event.key)
  const isOurs =
    event.target.tagName === "INPUT"
      ? WRITING_KEYS.includes(event.key)
      : event.key !== "Enter"
  if (key < 0 || !isOurs) return
  const { wasm, handle } = house
  if (!wasm.key_surface(handle, nowNs(), key, event.shiftKey)) return
  event.preventDefault()
  wake()
  if (event.key === "Enter" && isTouched.matches) event.target.blur()
}

function tell(message) {
  const { wasm, handle } = house
  withBytes(encoder.encode(JSON.stringify(message)), (at, length) =>
    wasm.tell_surface(handle, at, length)
  )
  wake()
}

function deliver() {
  const letter = readLetter(house.wasm.read_surface_outbox)
  if (letter === null) return
  const { errands, pictures, announcement, kept, address, visit } = letter

  for (const errand of errands) void run(errand)
  if (pictures !== null) showPictures(pictures)
  if (announcement !== null) announce(announcement)
  if (kept !== null) localStorage.setItem(KEPT, kept)
  if (address !== null) showAddress(address)
  if (visit?.Here) location.assign(visit.Here.url)
  if (visit?.Aside)
    window.open(visit.Aside.url, "_blank", "noopener,noreferrer")
}

function readAloud() {
  const lines = readLetter(house.wasm.read_surface_story)
  if (lines === null) return
  for (const [index, { text, is_heading }] of lines.entries()) {
    const old = story.children[index]
    const tag = is_heading ? "H2" : "P"
    const line = old?.tagName === tag ? old : document.createElement(tag)
    if (line.textContent !== text) line.textContent = text
    if (line !== old) old ? old.replaceWith(line) : story.append(line)
  }
  while (story.children.length > lines.length) story.lastChild.remove()
}

function showAddress({ path, title }) {
  document.title = title
  const isInRoom = path.split("?")[0] === location.pathname
  history[isInRoom ? "replaceState" : "pushState"](null, "", path)
}

function arrive() {
  tell({
    Arrived: {
      path: location.pathname,
      query: location.search.slice(1),
      cookies: document.cookie,
    },
  })
  history.replaceState(null, "", location.pathname)
}

function furnishFields() {
  for (const input of access.querySelectorAll("input")) {
    input.enterKeyHint = "done"
    if (SECRET.test(input.ariaLabel)) input.type = "password"
  }
}

async function fetched({ method, path, body }) {
  const response = await fetch(path, {
    method,
    body,
    cache: "no-store",
    headers: body === null ? {} : { "Content-Type": "application/json" },
    signal: AbortSignal.timeout(PATIENCE_MS),
  })

  return {
    status: response.status,
    bytes: new Uint8Array(await response.arrayBuffer()),
  }
}

async function run({ request, ...letter }) {
  const { status, bytes } = await fetched(letter).catch(() => ({
    status: 0,
    bytes: new Uint8Array(),
  }))
  const { wasm, handle } = house
  withBytes(bytes, (at, length) =>
    wasm.answer_surface(handle, request, status, at, length)
  )
  wake()
}

const tellTime = () =>
  tell({
    Clock: {
      unix_ms: Date.now(),
      at_ms: Math.round(performance.now()),
    },
  })

function followVisibility() {
  tellTime()
  tell(document.hidden ? "Hidden" : "Shown")
}

surface.addEventListener(
  "pointermove",
  ({ isTrusted, clientX, clientY, pointerId }) => {
    if (isTrusted) pointer = { clientX, clientY, pointerId }
  }
)
surface.addEventListener("pointerleave", () => {
  pointer = OUTSIDE
})

async function reopen() {
  const answer = await fetch(location.pathname, { cache: "no-store" }).catch(
    () => null
  )
  if (answer?.ok) location.reload()
  else setTimeout(reopen, REOPEN_MS)
}

function giveUp() {
  error.textContent = "The house could not open. Reload the page to try again."
  error.hidden = false
}

start({ captureScroll: true }).then((host) => {
  announce = host.announce
  openGlide(surface, () => house.wasm.grips_surface(house.handle))
  whenShown((slot, url, aspect) => tell({ Hung: { slot, url, aspect } }))
  document
    .querySelector("#back")
    .addEventListener("webglcontextlost", reopen)
  new MutationObserver(furnishFields).observe(access, {
    attributeFilter: ["aria-label"],
    childList: true,
    subtree: true,
  })
  for (const type of Object.keys(TOUCHES))
    window.addEventListener(type, feel, { capture: true, passive: false })
  window.addEventListener("keydown", pressKey)
  tellTime()
  tell({
    Settings: { idle: JSON.parse(document.documentElement.dataset.idle) },
  })
  tell({ Kept: { text: localStorage.getItem(KEPT) ?? "" } })
  window.addEventListener("popstate", arrive)
  arrive()
  document.addEventListener("visibilitychange", followVisibility)
  setInterval(tellTime, CLOCK_MS)
  setInterval(readAloud, READING_MS)
  followVisibility()
}, giveUp)
