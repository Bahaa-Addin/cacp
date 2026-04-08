import { randomUUID } from "node:crypto"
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
  RunDetails,
} from "@cacp/orchestration"
import type { Pool, PoolClient } from "pg"

interface ProjectRow {
  id: string
  slug: string
  name: string
  description: string
  created_at: Date | string
  updated_at: Date | string
}

interface RunRow {
  id: string
  project_id: string
  trigger_kind: string
  title: string
  summary: string
  status: Run["status"]
  error_message: string | null
  created_at: Date | string
  updated_at: Date | string
  started_at: Date | string | null
  completed_at: Date | string | null
}

interface ArtifactRow {
  id: string
  project_id: string
  run_id: string
  kind: string
  title: string
  storage_key: string
  storage_provider: string
  byte_length: number
  created_at: Date | string
}

interface EventRow {
  id: string
  project_id: string
  run_id: string | null
  level: Event["level"]
  type: string
  message: string
  source: Event["source"]
  provider: string | null
  metadata: Record<string, unknown> | null
  created_at: Date | string
}

function toIso(value: Date | string): string {
  return value instanceof Date ? value.toISOString() : value
}

function toOptionalIso(value: Date | string | null): string | null {
  if (value === null) {
    return null
  }

  return toIso(value)
}

function mapProject(row: ProjectRow): Project {
  return {
    id: row.id,
    slug: row.slug,
    name: row.name,
    description: row.description,
    createdAt: toIso(row.created_at),
    updatedAt: toIso(row.updated_at),
  }
}

function mapRun(row: RunRow): Run {
  return {
    id: row.id,
    projectId: row.project_id,
    triggerKind: row.trigger_kind,
    title: row.title,
    summary: row.summary,
    status: row.status,
    errorMessage: row.error_message,
    createdAt: toIso(row.created_at),
    updatedAt: toIso(row.updated_at),
    startedAt: toOptionalIso(row.started_at),
    completedAt: toOptionalIso(row.completed_at),
  }
}

function mapArtifact(row: ArtifactRow): Artifact {
  return {
    id: row.id,
    projectId: row.project_id,
    runId: row.run_id,
    kind: row.kind,
    title: row.title,
    storageKey: row.storage_key,
    storageProvider: row.storage_provider,
    byteLength: row.byte_length,
    createdAt: toIso(row.created_at),
  }
}

function mapEvent(row: EventRow): Event {
  return {
    id: row.id,
    projectId: row.project_id,
    runId: row.run_id,
    level: row.level,
    type: row.type,
    message: row.message,
    source: row.source,
    provider: row.provider,
    metadata: row.metadata ?? {},
    createdAt: toIso(row.created_at),
  }
}

function requireRow<T>(row: T | undefined, message: string): T {
  if (!row) {
    throw new Error(message)
  }

  return row
}

async function getRunForUpdate(
  client: PoolClient,
  runId: string,
): Promise<RunRow> {
  const result = await client.query<RunRow>(
    "SELECT * FROM runs WHERE id = $1 FOR UPDATE",
    [runId],
  )

  const row = result.rows[0]
  if (!row) {
    throw new Error(`Run ${runId} not found`)
  }

  return row
}

export class PostgresControlPlaneRepository implements ControlPlaneRepository {
  constructor(private readonly pool: Pool) {}

  async ping(): Promise<boolean> {
    await this.pool.query("SELECT 1")
    return true
  }

  async ensureDemoProject(): Promise<Project> {
    const projectId = "demo-project"
    const result = await this.pool.query<ProjectRow>(
      `
        INSERT INTO projects (id, slug, name, description)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (slug)
        DO UPDATE SET
          name = EXCLUDED.name,
          description = EXCLUDED.description
        RETURNING *
      `,
      [
        projectId,
        "demo-control-plane",
        "CACP Demo Workspace",
        "A seeded local workspace for observing demo runs.",
      ],
    )

    return mapProject(
      requireRow(result.rows[0], "Failed to seed the demo project"),
    )
  }

  async getDashboardSnapshot(): Promise<DashboardSnapshot> {
    const project = await this.ensureDemoProject()

    const [runsResult, eventsResult] = await Promise.all([
      this.pool.query<RunRow>(
        `
          SELECT *
          FROM runs
          WHERE project_id = $1
          ORDER BY created_at DESC
          LIMIT 8
        `,
        [project.id],
      ),
      this.pool.query<EventRow>(
        `
          SELECT *
          FROM events
          WHERE project_id = $1
          ORDER BY created_at DESC
          LIMIT 12
        `,
        [project.id],
      ),
    ])

    return {
      project,
      runs: runsResult.rows.map(mapRun),
      events: eventsResult.rows.map(mapEvent),
    }
  }

  async getRunDetails(runId: string): Promise<RunDetails | null> {
    const runResult = await this.pool.query<RunRow>(
      "SELECT * FROM runs WHERE id = $1",
      [runId],
    )
    const runRow = runResult.rows[0]
    if (!runRow) {
      return null
    }

    const [artifactsResult, eventsResult] = await Promise.all([
      this.pool.query<ArtifactRow>(
        `
          SELECT *
          FROM artifacts
          WHERE run_id = $1
          ORDER BY created_at DESC
        `,
        [runId],
      ),
      this.pool.query<EventRow>(
        `
          SELECT *
          FROM events
          WHERE run_id = $1
          ORDER BY created_at DESC
        `,
        [runId],
      ),
    ])

    return {
      run: mapRun(runRow),
      artifacts: artifactsResult.rows.map(mapArtifact),
      events: eventsResult.rows.map(mapEvent),
    }
  }

  async createDemoRun(projectId: string): Promise<Run> {
    const result = await this.pool.query<RunRow>(
      `
        INSERT INTO runs (id, project_id, trigger_kind, title, summary, status)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING *
      `,
      [
        randomUUID(),
        projectId,
        "dashboard-demo",
        "Bootstrap demo run",
        "A thin end-to-end run triggered from the control-plane dashboard.",
        "queued",
      ],
    )

    return mapRun(requireRow(result.rows[0], "Failed to create demo run"))
  }

  async claimNextQueuedRun(): Promise<Run | null> {
    const client = await this.pool.connect()
    try {
      await client.query("BEGIN")
      const result = await client.query<RunRow>(`
        WITH next_run AS (
          SELECT id
          FROM runs
          WHERE status = 'queued'
          ORDER BY created_at ASC
          LIMIT 1
          FOR UPDATE SKIP LOCKED
        )
        UPDATE runs
        SET
          status = 'running',
          started_at = NOW(),
          updated_at = NOW()
        WHERE id = (SELECT id FROM next_run)
        RETURNING *
      `)
      await client.query("COMMIT")

      const row = result.rows[0]
      return row ? mapRun(row) : null
    } catch (error) {
      await client.query("ROLLBACK")
      throw error
    } finally {
      client.release()
    }
  }

  async completeRunWithArtifact(input: {
    runId: string
    artifact: ArtifactRecordInput
  }): Promise<{ run: Run; artifact: Artifact }> {
    const client = await this.pool.connect()
    try {
      await client.query("BEGIN")

      const currentRun = await getRunForUpdate(client, input.runId)
      assertRunTransition(currentRun.status, "completed")

      const artifactResult = await client.query<ArtifactRow>(
        `
          INSERT INTO artifacts (
            id,
            project_id,
            run_id,
            kind,
            title,
            storage_key,
            storage_provider,
            byte_length
          )
          VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
          RETURNING *
        `,
        [
          randomUUID(),
          input.artifact.projectId,
          input.artifact.runId,
          input.artifact.kind,
          input.artifact.title,
          input.artifact.storageKey,
          input.artifact.storageProvider,
          input.artifact.byteLength,
        ],
      )

      const runResult = await client.query<RunRow>(
        `
          UPDATE runs
          SET
            status = 'completed',
            error_message = NULL,
            completed_at = NOW(),
            updated_at = NOW()
          WHERE id = $1
          RETURNING *
        `,
        [input.runId],
      )

      await client.query("COMMIT")

      return {
        run: mapRun(requireRow(runResult.rows[0], "Failed to complete run")),
        artifact: mapArtifact(
          requireRow(
            artifactResult.rows[0],
            "Failed to persist artifact metadata",
          ),
        ),
      }
    } catch (error) {
      await client.query("ROLLBACK")
      throw error
    } finally {
      client.release()
    }
  }

  async failRun(input: { runId: string; errorMessage: string }): Promise<Run> {
    const client = await this.pool.connect()
    try {
      await client.query("BEGIN")
      const currentRun = await getRunForUpdate(client, input.runId)
      assertRunTransition(currentRun.status, "failed")

      const runResult = await client.query<RunRow>(
        `
          UPDATE runs
          SET
            status = 'failed',
            error_message = $2,
            completed_at = NOW(),
            updated_at = NOW()
          WHERE id = $1
          RETURNING *
        `,
        [input.runId, input.errorMessage],
      )
      await client.query("COMMIT")
      return mapRun(
        requireRow(runResult.rows[0], "Failed to mark run as failed"),
      )
    } catch (error) {
      await client.query("ROLLBACK")
      throw error
    } finally {
      client.release()
    }
  }

  async recordEvent(event: Event): Promise<void> {
    await this.pool.query(
      `
        INSERT INTO events (
          id,
          project_id,
          run_id,
          level,
          type,
          message,
          source,
          provider,
          metadata
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::jsonb)
      `,
      [
        event.id,
        event.projectId,
        event.runId,
        event.level,
        event.type,
        event.message,
        event.source,
        event.provider,
        JSON.stringify(event.metadata),
      ],
    )
  }
}
