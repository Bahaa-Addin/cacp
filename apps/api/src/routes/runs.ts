import { loadRunDetails, queueDemoRun } from "@cacp/orchestration"
import type { FastifyInstance } from "fastify"
import type { ApiContext } from "../context.js"

export async function registerRunRoutes(
  app: FastifyInstance,
  context: ApiContext,
): Promise<void> {
  app.get<{ Params: { id: string } }>(
    "/v1/runs/:id",
    async (request, reply) => {
      const details = await loadRunDetails(
        context.repository,
        request.params.id,
      )

      if (!details) {
        reply.code(404)
        return {
          message: `Run ${request.params.id} was not found`,
        }
      }

      return details
    },
  )

  app.post("/v1/runs/demo", async (_request, reply) => {
    const run = await queueDemoRun({
      repository: context.repository,
      observability: context.observability,
    })

    reply.code(202)
    return {
      run,
    }
  })
}
