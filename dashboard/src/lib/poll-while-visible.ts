type Polling =
  | { state: "scheduled"; timer: ReturnType<typeof setTimeout> }
  | { state: "reading" }
  | { state: "hidden" }
  | { state: "disposed" }

export function pollWhileVisible<T>(
  read: () => Promise<T>,
  update: (result?: T) => void,
  delayMs: () => number
): () => void {
  let polling: Polling = { state: "hidden" }

  function enter(next: Polling): void {
    if (polling.state === "scheduled") clearTimeout(polling.timer)
    polling = next
  }

  function schedule(): void {
    if (polling.state === "disposed") return

    if (document.visibilityState === "hidden") {
      enter({ state: "hidden" })

      return
    }

    enter({
      state: "scheduled",
      timer: setTimeout(() => {
        void refresh()
      }, delayMs()),
    })
  }

  function disposed(): boolean {
    return polling.state === "disposed"
  }

  async function refresh(): Promise<void> {
    if (disposed()) return

    update()

    if (polling.state === "reading" || disposed()) return
    enter({ state: "reading" })

    const result = await read()

    if (disposed()) return

    update(result)
    schedule()
  }

  function visibilityChanged(): void {
    if (document.visibilityState === "hidden") {
      if (polling.state === "scheduled") enter({ state: "hidden" })

      return
    }

    void refresh()
  }

  schedule()
  document.addEventListener("visibilitychange", visibilityChanged)

  return () => {
    enter({ state: "disposed" })
    document.removeEventListener("visibilitychange", visibilityChanged)
  }
}
