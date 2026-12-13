import "@tanstack/react-start/server-only"
import { z } from "zod"
import {
  readResource as read,
  resourceFailure,
  saveChange,
  type Change,
} from "./openhome.server"
import { householdUser } from "./wishlist"
import {
  importantDate,
  importantDates,
  type ImportantDateCommand,
  type ImportantDateMutation,
  type ImportantDatesState,
} from "./important-dates"

export async function readImportantDates(): Promise<ImportantDatesState> {
  const [owners, dates] = await Promise.all([
    read("/api/household-users", householdUser.array()),
    read("/api/important-dates", importantDates),
  ])

  if (owners.state !== "available") return owners

  if (dates.state !== "available") return dates

  return {
    state: "available",
    owners: owners.data,
    on: dates.data.on,
    dates: dates.data.dates,
  }
}

export async function readIdleDates(): Promise<ImportantDatesState> {
  const dates = await read("/api/important-dates", importantDates, {
    show_when_idle: "true",
  })

  if (dates.state !== "available") return dates

  return {
    state: "available",
    owners: [],
    on: dates.data.on,
    dates: dates.data.dates,
  }
}

export async function writeImportantDate(
  command: ImportantDateCommand
): Promise<ImportantDateMutation> {
  let request: Change

  switch (command.action) {
    case "add":
      request = {
        path: "/api/important-dates",
        method: "POST",
        schema: z.object({
          important_date: importantDate,
          replayed: z.boolean(),
        }),
        json: {
          title: command.title,
          date: command.date,
          kind: command.kind,
          person_ids: command.person_ids,
          show_when_idle: command.show_when_idle,
          request_id: command.request_id,
        },
      }
      break
    case "edit":
      request = {
        path: `/api/important-dates/${command.date_id}`,
        method: "PATCH",
        schema: importantDate,
        json: {
          title: command.title,
          date: command.date,
          kind: command.kind,
          person_ids: command.person_ids,
          show_when_idle: command.show_when_idle,
        },
      }
      break
    case "remove":
      request = {
        path: `/api/important-dates/${command.date_id}`,
        method: "DELETE",
      }
      break
  }

  return saveChange(request, resourceFailure)
}
