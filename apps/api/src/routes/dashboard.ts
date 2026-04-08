import { loadDashboard } from "@cacp/orchestration"
import type { FastifyInstance } from "fastify"
import type { ApiContext } from "../context.js"
import { getInfraStatus } from "../infra.js"

export async function registerDashboardRoutes(
  app: FastifyInstance,
  context: ApiContext,
): Promise<void> {
  app.get("/v1/dashboard", async () => {
    const snapshot = await loadDashboard(context.repository)
    const infra = await getInfraStatus(context)

    return {
      ...snapshot,
      infra,
    }
  })
}
