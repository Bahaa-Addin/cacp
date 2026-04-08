import {
  type ArtifactStoragePort,
  buildArtifactStorageAdapter,
  ConsoleObservabilityAdapter,
  createPgPool,
  type ObservabilityPort,
  PostgresControlPlaneRepository,
} from "@cacp/adapters"
import { type AppEnv, loadAppEnv } from "@cacp/config"
import {
  type ControlPlaneRepository,
  initializeDemoProject,
} from "@cacp/orchestration"
import type { Pool } from "pg"

export interface ApiContext {
  env: AppEnv
  pool: Pool
  repository: ControlPlaneRepository
  observability: ObservabilityPort
  artifactStorage: ArtifactStoragePort
}

export async function createApiContext(
  env = loadAppEnv(),
): Promise<ApiContext> {
  const pool = createPgPool(env)
  const repository = new PostgresControlPlaneRepository(pool)
  await initializeDemoProject(repository)

  return {
    env,
    pool,
    repository,
    observability: new ConsoleObservabilityAdapter("api-console"),
    artifactStorage: buildArtifactStorageAdapter(env),
  }
}

export async function disposeApiContext(context: ApiContext): Promise<void> {
  await context.pool.end()
}
