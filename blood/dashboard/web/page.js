import { start } from "./host.js"

const OUTBOX_BYTES = 16384
const OUTSIDE = { clientX: -1, clientY: -1 }

const encoder = new TextEncoder()
const decoder = new TextDecoder()
const instantiate = WebAssembly.instantiate

const template = document.querySelector("template")
template.replaceWith(template.content)
const surface = document.querySelector("#surface")
const spoken = document.querySelector("#summary")

let panel
let pointer = OUTSIDE
let announce = () => false
let outbox = { errand: null, summary: "", announcement: "", visit: null, height: 0 }

WebAssembly.instantiate = async (bytes, imports) => {
  const { module, instance } = await instantiate(bytes, imports)
  const wasm = instance.exports

  const exports = {
    ...wasm,
    open_surface(...size) {
      const handle = wasm.open_surface(...size)
      panel = { wasm, handle, at: wasm.blood_alloc(OUTBOX_BYTES, 16) }

      return handle
    },
    step_surface(...event) {
      queueMicrotask(deliver)

      return wasm.step_surface(...event)
    },
  }

  return { module, instance: { exports } }
}

function readOutbox() {
  const { wasm, handle, at } = panel
  const length = wasm.read_surface_outbox(handle, at, OUTBOX_BYTES)

  return JSON.parse(
    decoder.decode(new Uint8Array(wasm.memory.buffer, at, length))
  )
}

function deliver() {
  const before = outbox
  outbox = readOutbox()
  const { errand, summary, announcement, visit, height } = outbox

  if (height !== before.height) surface.style.height = `${height}px`

  if (summary !== before.summary) spoken.textContent = summary

  if (announcement !== before.announcement) announce(announcement)

  if (visit !== null && visit !== before.visit) location.assign(visit)

  if (errand !== null && errand.request !== before.errand?.request)
    void run(errand)
}

function tell(text) {
  const { wasm, handle } = panel
  const message = encoder.encode(text)
  const at = wasm.blood_alloc(message.length, 16)
  new Uint8Array(wasm.memory.buffer, at, message.length).set(message)
  const isUnderstood = Boolean(wasm.tell_surface(handle, at, message.length))
  wasm.blood_free(at, message.length)
  surface.dispatchEvent(
    new PointerEvent("pointermove", { ...pointer, isPrimary: true })
  )

  return isUnderstood
}

async function run({ request, path, change }) {
  const sent =
    change === null
      ? {}
      : {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: change,
        }

  const read = await fetch(path, { cache: "no-store", ...sent })
    .then((response) => (response.ok ? response.text() : ""))
    .catch(() => "")

  if (!tell(`{"Answer":{"request":${request},"read":${read}}}`))
    tell(`{"Lose":{"request":${request}}}`)
}

function followVisibility() {
  tell(document.hidden ? `"Hidden"` : `"Shown"`)
}

surface.addEventListener("pointermove", ({ isTrusted, clientX, clientY }) => {
  if (isTrusted) pointer = { clientX, clientY }
})
surface.addEventListener("pointerleave", () => {
  pointer = OUTSIDE
})

start().then(
  (host) => {
    announce = host.announce
    document.addEventListener("visibilitychange", followVisibility)
    followVisibility()
  },
  () => {
    const error = document.querySelector("#error")
    error.textContent = "The panel could not start. Reload the page to try again."
    error.hidden = false
  }
)
