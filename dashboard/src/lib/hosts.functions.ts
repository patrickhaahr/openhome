import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { hostCommand, hostName } from "./hosts"

export const getHost = createServerFn({ method: "GET" })
  .validator(hostName)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { requestHost } = await import("./hosts.server")

    return requestHost(data)
  })

export const changeHost = createServerFn({ method: "POST" })
  .validator(hostCommand)
  .handler(async ({ data }) => {
    setResponseHeader("Cache-Control", "no-store")
    const { requestHost } = await import("./hosts.server")

    return requestHost(data.host, data.action)
  })
