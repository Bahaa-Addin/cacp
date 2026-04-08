import { createPgPool, runSqlMigrations } from "@cacp/adapters"
import { loadRunDetails, queueDemoRun } from "@cacp/orchestration"
import { createTestEnv, resetControlPlaneTables } from "@cacp/testing"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import {
  createWorkerContext,
  createWorkerState,
  disposeWorkerContext,
  runWorkerCycle,
  type WorkerContext,
} from "../../apps/worker/src/worker.js"

const env = createTestEnv({
  ARTIFACT_STORAGE_MODE: "filesystem",
})

const workerDatabaseReady = await (async () => {
  const pool = createPgPool(env)
  try {
    await runSqlMigrations(pool)
    return true
  } catch {
    return false
  } finally {
    await pool.end().catch(() => undefined)
  }
})()

const workerDescribe = workerDatabaseReady ? describe.sequential : describe.skip

workerDescribe("worker integration", () => {
  let context: WorkerContext

  beforeEach(async () => {
    context = await createWorkerContext(env)
    await resetControlPlaneTables(context.pool)
    await context.repository.ensureDemoProject()
  })

  afterEach(async () => {
    await disposeWorkerContext(context)
  })

  it("claims a queued run, writes an artifact, and records completion", async () => {
    const run = await queueDemoRun({
      repository: context.repository,
      observability: context.observability,
    })
    const state = createWorkerState()

    await runWorkerCycle(context, state)

    const details = await loadRunDetails(context.repository, run.id)

    expect(details?.run.status).toBe("completed")
    expect(details?.artifacts).toHaveLength(1)
    expect(details?.artifacts[0]?.storageProvider).toBe("filesystem")
    expect(details?.events.map((event) => event.type)).toContain(
      "run.completed",
    )
    expect(state.lastRunId).toBe(run.id)
  })
})
