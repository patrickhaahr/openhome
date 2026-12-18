import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { householdUser } from "./wishlist"

export const integrationMembers = createServerFn({ method: "GET" }).handler(
  async () => {
    setResponseHeader("Cache-Control", "no-store")
    const { readResource } = await import("./openhome.server")

    return readResource("/api/household-users", householdUser.array())
  }
)
