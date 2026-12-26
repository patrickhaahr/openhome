const SLACK = 9
const KEPT_PER_MS = 0.996
const SLOWEST = 0.02
const LONGEST_REST_MS = 60
const SIDEWAYS = 1
const WHOLE = 2

function courseOf({ x, y }, { clientX, clientY }, grip) {
  const across = Math.abs(clientX - x)
  const along = Math.abs(clientY - y)
  switch (grip) {
    case WHOLE:
      return "held"
    case SIDEWAYS:
      if (Math.hypot(across, along) < SLACK) return "waiting"
      return along > across ? "panning" : "held"
    default:
      return along < SLACK ? "passing" : "panning"
  }
}

export function openGlide(surface, gripOf) {
  let stroke = null
  let gliding = 0

  function scroll({ x, y }, deltaY) {
    surface.dispatchEvent(
      new WheelEvent("wheel", {
        clientX: x,
        clientY: y,
        deltaY,
        cancelable: true,
      })
    )
  }

  function glide(from, speed, before) {
    gliding = requestAnimationFrame((now) => {
      const passed = Math.min(now - before, 40)
      const slower = speed * KEPT_PER_MS ** passed
      if (Math.abs(slower) < SLOWEST) return
      scroll(from, slower * passed)
      glide(from, slower, now)
    })
  }

  function letGo() {
    surface.dispatchEvent(
      new PointerEvent("pointercancel", {
        pointerId: stroke.id,
        isPrimary: true,
      })
    )
  }

  function pan({ clientY, timeStamp }) {
    const moved = stroke.level - clientY
    const passed = Math.max(timeStamp - stroke.at, 1)
    stroke.speed = stroke.speed * 0.4 + (moved / passed) * 0.6
    stroke.level = clientY
    stroke.at = timeStamp
    scroll(stroke, moved)
  }

  function begin(event) {
    cancelAnimationFrame(gliding)
    if (event.pointerType !== "touch" || !event.isPrimary) return
    stroke = {
      id: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      level: event.clientY,
      at: event.timeStamp,
      speed: 0,
      course: "passing",
    }
  }

  function follow(event) {
    if (event.pointerId !== stroke?.id || !event.isTrusted) return
    if (stroke.course === "passing" || stroke.course === "waiting") {
      stroke.course = courseOf(stroke, event, gripOf())
      if (stroke.course === "panning") letGo()
    }
    if (stroke.course === "panning") pan(event)
    if (stroke.course === "panning" || stroke.course === "waiting")
      event.stopImmediatePropagation()
  }

  function end(event) {
    if (event.pointerId !== stroke?.id || !event.isTrusted) return
    const { course, speed, at } = stroke
    if (course === "panning" && event.timeStamp - at < LONGEST_REST_MS)
      glide(stroke, speed, performance.now())
    stroke = null
  }

  surface.addEventListener("pointerdown", begin)
  surface.addEventListener("pointermove", follow, { capture: true })
  surface.addEventListener("pointerup", end)
  surface.addEventListener("pointercancel", end)
}
