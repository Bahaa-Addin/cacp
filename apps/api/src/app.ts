import cors from "@fastify/cors"
import Fastify from "fastify"
import type { ApiContext } from "./context.js"
import { registerDashboardRoutes } from "./routes/dashboard.js"
import { registerHealthRoutes } from "./routes/health.js"
import { registerRunRoutes } from "./routes/runs.js"

export async function buildApiServer(context: ApiContext) {
  const app = Fastify({
    logger: true,
  })

  await app.register(cors, {
    origin: [context.env.webOrigin],
  })

  await registerHealthRoutes(app, context)
  await registerDashboardRoutes(app, context)
  await registerRunRoutes(app, context)

  return app
}
