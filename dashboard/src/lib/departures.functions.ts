import { createServerFn } from "@tanstack/react-start"
import { setResponseHeader } from "@tanstack/react-start/server"
import { dataModeOfRequest } from "./demo/demo.server"
import { readDepartures } from "./departures.server"

export const getDepartures = createServerFn({ method: "GET" }).handler(() => {
  setResponseHeader("Cache-Control", "no-store")

  return readDepartures(dataModeOfRequest())
})
