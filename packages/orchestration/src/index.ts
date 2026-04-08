import {
  type Artifact,
  assertRunTransition,
  type Event,
  type Project,
  type Run,
} from "@cacp/domain"
import { createDomainEvent } from "@cacp/observability"

export interface DashboardSnapshot {
  project: Project
  runs: Run[]
  events: Event[]
}

export interface RunDetails {
  run: Run
  artifacts: Artifact[]
  events: Event[]
}

export interface ArtifactRecordInput {
  projectId: string
  runId: string
  kind: string
  title: string
  storageKey: string
  storageProvider: string
  byteLength: number
}

export interface ControlPlaneRepository {
  ping(): Promise<boolean>
  ensureDemoProject(): Promise<Project>
  getDashboardSnapshot(): Promise<DashboardSnapshot>
  getRunDetails(runId: string): Promise<RunDetails | null>
  createDemoRun(projectId: string): Promise<Run>
  claimNextQueuedRun(): Promise<Run | null>
  completeRunWithArtifact(input: {
    runId: string
    artifact: ArtifactRecordInput
  }): Promise<{ run: Run; artifact: Artifact }>
  failRun(input: { runId: string; errorMessage: string }): Promise<Run>
  recordEvent(event: Event): Promise<void>
}

export interface EventSink {
  emit(event: Event): Promise<void>
}

export interface OrchestrationDeps {
  repository: ControlPlaneRepository
  observability: EventSink
}

async function emitLifecycleEvent(
  deps: OrchestrationDeps,
  input: Parameters<typeof createDomainEvent>[0],
): Promise<Event> {
  const event = createDomainEvent(input)
  await deps.repository.recordEvent(event)
  await deps.observability.emit(event)
  return event
}

export async function initializeDemoProject(
  repository: ControlPlaneRepository,
): Promise<Project> {
  return repository.ensureDemoProject()
}

export async function loadDashboard(
  repository: ControlPlaneRepository,
): Promise<DashboardSnapshot> {
  return repository.getDashboardSnapshot()
}

export async function loadRunDetails(
  repository: ControlPlaneRepository,
  runId: string,
): Promise<RunDetails | null> {
  return repository.getRunDetails(runId)
}

export async function queueDemoRun(
  deps: OrchestrationDeps,
  source: "api" | "system" = "api",
): Promise<Run> {
  const project = await deps.repository.ensureDemoProject()
  const run = await deps.repository.createDemoRun(project.id)

  await emitLifecycleEvent(deps, {
    projectId: project.id,
    runId: run.id,
    type: "run.queued",
    message: `Queued demo run ${run.id}`,
    source,
    metadata: {
      status: run.status,
      title: run.title,
    },
  })

  return run
}

export async function claimNextQueuedRun(
  deps: OrchestrationDeps,
): Promise<Run | null> {
  const run = await deps.repository.claimNextQueuedRun()
  if (!run) {
    return null
  }

  await emitLifecycleEvent(deps, {
    projectId: run.projectId,
    runId: run.id,
    type: "run.started",
    message: `Started demo run ${run.id}`,
    source: "worker",
    metadata: {
      status: run.status,
    },
  })

  return run
}

export async function completeDemoRun(
  deps: OrchestrationDeps,
  input: { run: Run; artifact: ArtifactRecordInput },
): Promise<{ run: Run; artifact: Artifact }> {
  assertRunTransition(input.run.status, "completed")
  const result = await deps.repository.completeRunWithArtifact({
    runId: input.run.id,
    artifact: input.artifact,
  })

  await emitLifecycleEvent(deps, {
    projectId: result.run.projectId,
    runId: result.run.id,
    type: "run.completed",
    message: `Completed demo run ${result.run.id}`,
    source: "worker",
    metadata: {
      artifactId: result.artifact.id,
      storageProvider: result.artifact.storageProvider,
    },
  })

  return result
}

export async function failRun(
  deps: OrchestrationDeps,
  input: {
    run: Run
    errorMessage: string
    source?: "api" | "worker" | "system"
  },
): Promise<Run> {
  assertRunTransition(input.run.status, "failed")
  const failedRun = await deps.repository.failRun({
    runId: input.run.id,
    errorMessage: input.errorMessage,
  })

  await emitLifecycleEvent(deps, {
    projectId: failedRun.projectId,
    runId: failedRun.id,
    type: "run.failed",
    message: input.errorMessage,
    source: input.source ?? "worker",
    level: "error",
    metadata: {
      status: failedRun.status,
    },
  })

  return failedRun
}
