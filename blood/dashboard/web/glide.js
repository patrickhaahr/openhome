const SLACK = 9
const KEPT_PER_MS = 0.996
const SLOWEST = 0.02
const LONGEST_REST_MS = 60

export function openGlide(surface, isGripped) {
  let finger = null
  let gliding = 0

  function scroll({ x, y }, deltaX, deltaY) {
    surface.dispatchEvent(
      new WheelEvent("wheel", {
        clientX: x,
        clientY: y,
        deltaX,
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
      scroll(from, 0, slower * passed)
      glide(from, slower, now)
    })
  }

  surface.addEventListener("pointerdown", (event) => {
    cancelAnimationFrame(gliding)
    if (event.pointerType !== "touch" || !event.isPrimary) return
    finger = {
      id: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      at: event.timeStamp,
      speed: 0,
      isPanning: false,
    }
  })

  surface.addEventListener("pointermove", (event) => {
    if (finger === null || !event.isTrusted || event.pointerId !== finger.id)
      return
    const moved = finger.y - event.clientY
    if (!finger.isPanning) {
      if (Math.abs(moved) < SLACK || isGripped()) return
      finger.isPanning = true
      surface.dispatchEvent(
        new PointerEvent("pointercancel", {
          pointerId: finger.id,
          isPrimary: true,
        })
      )
    }
    const passed = Math.max(event.timeStamp - finger.at, 1)
    finger.speed = finger.speed * 0.4 + (moved / passed) * 0.6
    finger.x = event.clientX
    finger.y = event.clientY
    finger.at = event.timeStamp
    scroll(finger, 0, moved)
  })

  for (const ending of ["pointerup", "pointercancel"])
    surface.addEventListener(ending, (event) => {
      if (finger === null || !event.isTrusted) return
      const { isPanning, speed, at } = finger
      if (isPanning && event.timeStamp - at < LONGEST_REST_MS)
        glide(finger, speed, performance.now())
      finger = null
    })
}
