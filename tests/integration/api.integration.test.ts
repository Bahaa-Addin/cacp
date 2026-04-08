import { createPgPool, runSqlMigrations } from "@cacp/adapters"
import { createTestEnv, resetControlPlaneTables } from "@cacp/testing"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { buildApiServer } from "../../apps/api/src/app.js"
import {
  type ApiContext,
  createApiContext,
  disposeApiContext,
} from "../../apps/api/src/context.js"

const env = createTestEnv({
  WORKER_BASE_URL: "http://127.0.0.1:4999",
})

const apiDatabaseReady = await (async () => {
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

const integrationDescribe = apiDatabaseReady
  ? describe.sequential
  : describe.skip

integrationDescribe("API integration", () => {
  let context: ApiContext
  let app: Awaited<ReturnType<typeof buildApiServer>>

  beforeEach(async () => {
    context = await createApiContext(env)
    await resetControlPlaneTables(context.pool)
    await context.repository.ensureDemoProject()
    app = await buildApiServer(context)
  })

  afterEach(async () => {
    await app.close()
    await disposeApiContext(context)
  })

  it("returns health and dashboard responses against the migrated schema", async () => {
    const healthResponse = await app.inject({
      method: "GET",
      url: "/health",
    })
    const dashboardResponse = await app.inject({
      method: "GET",
      url: "/v1/dashboard",
    })

    expect(healthResponse.statusCode).toBe(200)
    expect(healthResponse.json().infra.database).toBe("healthy")
    expect(dashboardResponse.statusCode).toBe(200)
    expect(dashboardResponse.json().project.slug).toBe("demo-control-plane")
  })

  it("queues and retrieves a demo run", async () => {
    const createRunResponse = await app.inject({
      method: "POST",
      url: "/v1/runs/demo",
    })

    expect(createRunResponse.statusCode).toBe(202)

    const runId = createRunResponse.json().run.id as string
    const runResponse = await app.inject({
      method: "GET",
      url: `/v1/runs/${runId}`,
    })

    expect(runResponse.statusCode).toBe(200)
    expect(runResponse.json().run.status).toBe("queued")
    expect(runResponse.json().artifacts).toEqual([])
  })
})
