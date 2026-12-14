import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { adguardAction } from "./adguard"

export const getAdguard = createServerFn({ method: "GET" }).handler(
  async () => {
    setResponseHeader("Cache-Control", "no-store")
    const { readAdguard } = await import("./adguard.server")

    return readAdguard()
  }
)

export const updateAdguard = createServerFn({ method: "POST" })
  .validator(adguardAction)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { changeAdguard } = await import("./adguard.server")

    return changeAdguard(data)
  })
