import { createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute(
  "/settings/integrations_/callback/$provider"
)({
  server: {
    handlers: {
      GET: async ({ request, params }) => {
        const { callback } = await import("@/lib/integrations.server")

        return callback(request, params.provider)
      },
    },
  },
})
