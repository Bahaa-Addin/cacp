import type { ApiContext } from "./context.js"

export interface InfraStatus {
  database: "healthy" | "unhealthy"
  worker: "reachable" | "unreachable"
  artifactStorage: string
  queue: "postgres-polling"
}

async function getWorkerStatus(
  workerBaseUrl: string,
): Promise<InfraStatus["worker"]> {
  try {
    const response = await fetch(`${workerBaseUrl}/health`, {
      signal: AbortSignal.timeout(750),
    })

    if (!response.ok) {
      return "unreachable"
    }

    return "reachable"
  } catch {
    return "unreachable"
  }
}

export async function getInfraStatus(
  context: ApiContext,
): Promise<InfraStatus> {
  const [databaseHealthy, worker] = await Promise.all([
    context.repository.ping().catch(() => false),
    getWorkerStatus(context.env.workerBaseUrl),
  ])

  return {
    database: databaseHealthy ? "healthy" : "unhealthy",
    worker,
    artifactStorage: context.artifactStorage.capabilities().provider,
    queue: "postgres-polling",
  }
}
