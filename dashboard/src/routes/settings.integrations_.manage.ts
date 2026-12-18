import { createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/settings/integrations_/manage")({
  server: {
    handlers: {
      POST: async ({ request }) => {
        const { manage } = await import("@/lib/integrations.server")

        return manage(request)
      },
    },
  },
})
