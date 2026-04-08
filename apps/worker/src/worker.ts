import { randomUUID } from "node:crypto"
import {
  type ArtifactStoragePort,
  buildArtifactStorageAdapter,
  ConsoleObservabilityAdapter,
  createPgPool,
  type ExecutionPort,
  FakeExecutionAdapter,
  InAppNotificationAdapter,
  type NotificationPort,
  type ObservabilityPort,
  PostgresControlPlaneRepository,
} from "@cacp/adapters"
import { type AppEnv, loadAppEnv } from "@cacp/config"
import {
  type ControlPlaneRepository,
  claimNextQueuedRun,
  completeDemoRun,
  failRun,
  initializeDemoProject,
} from "@cacp/orchestration"
import type { Pool } from "pg"

export interface WorkerContext {
  env: AppEnv
  pool: Pool
  repository: ControlPlaneRepository
  observability: ObservabilityPort
  artifactStorage: ArtifactStoragePort
  execution: ExecutionPort
  notifications: NotificationPort
}

export interface WorkerState {
  active: boolean
  lastPollAt: string | null
  lastRunId: string | null
  lastError: string | null
}

function createDemoArtifact(runId: string, commandOutput: string): string {
  return [
    "# Demo Run Handoff",
    "",
    `Run ID: ${runId}`,
    "",
    "## Outcome",
    "- The worker claimed a queued run through the orchestration service.",
    "- A demo artifact was written through the artifact storage adapter.",
    "- Structured lifecycle events were recorded for queue, start, and completion.",
    "",
    "## Execution Output",
    "```text",
    commandOutput,
    "```",
    "",
    "## Suggested Next Actions",
    "1. Replace the fake execution path with a real adapter contract.",
    "2. Add approval gating before long-running external operations.",
    "3. Enrich artifacts with release and changelog outputs.",
  ].join("\n")
}

export function createWorkerState(): WorkerState {
  return {
    active: false,
    lastPollAt: null,
    lastRunId: null,
    lastError: null,
  }
}

export async function createWorkerContext(
  env = loadAppEnv(),
): Promise<WorkerContext> {
  const pool = createPgPool(env)
  const repository = new PostgresControlPlaneRepository(pool)
  await initializeDemoProject(repository)

  return {
    env,
    pool,
    repository,
    observability: new ConsoleObservabilityAdapter("worker-console"),
    artifactStorage: buildArtifactStorageAdapter(env),
    execution: new FakeExecutionAdapter(),
    notifications: new InAppNotificationAdapter(),
  }
}

export async function disposeWorkerContext(
  context: WorkerContext,
): Promise<void> {
  await context.pool.end()
}

export async function runWorkerCycle(
  context: WorkerContext,
  state: WorkerState,
): Promise<void> {
  state.active = true
  state.lastPollAt = new Date().toISOString()

  const run = await claimNextQueuedRun({
    repository: context.repository,
    observability: context.observability,
  })

  if (!run) {
    state.active = false
    return
  }

  try {
    const executionResult = await context.execution.run({
      command: "demo-run",
      cwd: process.cwd(),
    })

    const artifactKey = `runs/${run.id}/${randomUUID()}-handoff.md`
    const body = createDemoArtifact(run.id, executionResult.stdout)
    const storedArtifact = await context.artifactStorage.put({
      key: artifactKey,
      body,
      contentType: "text/markdown; charset=utf-8",
    })

    const completed = await completeDemoRun(
      {
        repository: context.repository,
        observability: context.observability,
      },
      {
        run,
        artifact: {
          projectId: run.projectId,
          runId: run.id,
          kind: "handoff",
          title: "Demo run handoff",
          storageKey: storedArtifact.key,
          storageProvider: storedArtifact.provider,
          byteLength: storedArtifact.byteLength,
        },
      },
    )

    await context.notifications.send({
      subject: `Run ${completed.run.id} completed`,
      body: "The demo artifact is ready for review.",
      channel: "in-app",
    })

    state.lastRunId = completed.run.id
    state.lastError = null
  } catch (error) {
    state.lastError = error instanceof Error ? error.message : String(error)
    await failRun(
      {
        repository: context.repository,
        observability: context.observability,
      },
      {
        run,
        errorMessage: state.lastError,
      },
    )
  } finally {
    state.active = false
  }
}
