import type { FastifyInstance } from "fastify"
import type { ApiContext } from "../context.js"
import { getInfraStatus } from "../infra.js"

export async function registerHealthRoutes(
  app: FastifyInstance,
  context: ApiContext,
): Promise<void> {
  app.get("/health", async () => {
    return {
      status: "ok",
      service: "api",
      timestamp: new Date().toISOString(),
      infra: await getInfraStatus(context),
    }
  })
}
