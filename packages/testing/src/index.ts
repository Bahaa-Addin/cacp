import { randomUUID } from "node:crypto"
import { type AppEnv, loadAppEnv } from "@cacp/config"
import {
  type Artifact,
  assertRunTransition,
  type Event,
  type Project,
  type Run,
} from "@cacp/domain"
import type {
  ArtifactRecordInput,
  ControlPlaneRepository,
  DashboardSnapshot,
  EventSink,
  RunDetails,
} from "@cacp/orchestration"
import type { Pool } from "pg"

function now(): string {
  return new Date().toISOString()
}

function sortByNewest<T extends { createdAt: string }>(records: T[]): T[] {
  return [...records].sort((left, right) =>
    right.createdAt.localeCompare(left.createdAt),
  )
}

export class SpyEventSink implements EventSink {
  readonly events: Event[] = []

  async emit(event: Event): Promise<void> {
    this.events.push(event)
  }
}

export class InMemoryControlPlaneRepository implements ControlPlaneRepository {
  private project: Project | null = null
  private readonly runs: Run[] = []
  private readonly artifacts: Artifact[] = []
  private readonly events: Event[] = []

  async ping(): Promise<boolean> {
    return true
  }

  async ensureDemoProject(): Promise<Project> {
    if (!this.project) {
      const timestamp = now()
      this.project = {
        id: randomUUID(),
        slug: "demo-control-plane",
        name: "CACP Demo Workspace",
        description: "A seeded local workspace for observing demo runs.",
        createdAt: timestamp,
        updatedAt: timestamp,
      }
    }

    return this.project
  }

  async getDashboardSnapshot(): Promise<DashboardSnapshot> {
    const project = await this.ensureDemoProject()
    return {
      project,
      runs: sortByNewest(this.runs).slice(0, 8),
      events: sortByNewest(this.events).slice(0, 12),
    }
  }

  async getRunDetails(runId: string): Promise<RunDetails | null> {
    const run = this.runs.find((candidate) => candidate.id === runId)
    if (!run) {
      return null
    }

    return {
      run,
      artifacts: sortByNewest(
        this.artifacts.filter((artifact) => artifact.runId === runId),
      ),
      events: sortByNewest(
        this.events.filter((event) => event.runId === runId),
      ),
    }
  }

  async createDemoRun(projectId: string): Promise<Run> {
    const timestamp = now()
    const run: Run = {
      id: randomUUID(),
      projectId,
      triggerKind: "dashboard-demo",
      title: "Bootstrap demo run",
      summary:
        "A thin end-to-end run triggered from the control-plane dashboard.",
      status: "queued",
      errorMessage: null,
      createdAt: timestamp,
      updatedAt: timestamp,
      startedAt: null,
      completedAt: null,
    }
    this.runs.push(run)
    return run
  }

  async claimNextQueuedRun(): Promise<Run | null> {
    const nextRun = this.runs
      .filter((run) => run.status === "queued")
      .sort((left, right) => left.createdAt.localeCompare(right.createdAt))[0]

    if (!nextRun) {
      return null
    }

    assertRunTransition(nextRun.status, "running")
    nextRun.status = "running"
    nextRun.startedAt = now()
    nextRun.updatedAt = now()
    return nextRun
  }

  async completeRunWithArtifact(input: {
    runId: string
    artifact: ArtifactRecordInput
  }): Promise<{ run: Run; artifact: Artifact }> {
    const run = this.runs.find((candidate) => candidate.id === input.runId)
    if (!run) {
      throw new Error(`Run ${input.runId} not found`)
    }

    assertRunTransition(run.status, "completed")
    const timestamp = now()
    run.status = "completed"
    run.completedAt = timestamp
    run.updatedAt = timestamp

    const artifact: Artifact = {
      id: randomUUID(),
      createdAt: timestamp,
      ...input.artifact,
    }
    this.artifacts.push(artifact)

    return { run, artifact }
  }

  async failRun(input: { runId: string; errorMessage: string }): Promise<Run> {
    const run = this.runs.find((candidate) => candidate.id === input.runId)
    if (!run) {
      throw new Error(`Run ${input.runId} not found`)
    }

    assertRunTransition(run.status, "failed")
    run.status = "failed"
    run.errorMessage = input.errorMessage
    run.updatedAt = now()
    run.completedAt = now()
    return run
  }

  async recordEvent(event: Event): Promise<void> {
    this.events.push(event)
  }
}

export function createTestEnv(overrides: NodeJS.ProcessEnv = {}): AppEnv {
  return loadAppEnv({
    ...process.env,
    ARTIFACT_STORAGE_MODE: "filesystem",
    ...overrides,
  })
}

export async function resetControlPlaneTables(pool: Pool): Promise<void> {
  await pool.query(
    "TRUNCATE TABLE events, artifacts, runs, projects RESTART IDENTITY CASCADE",
  )
}
