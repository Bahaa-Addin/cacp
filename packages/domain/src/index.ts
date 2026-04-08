export type RunStatus = "queued" | "running" | "completed" | "failed"

export type EventLevel = "info" | "error"
export type EventSource = "api" | "worker" | "system"

export interface Project {
  id: string
  slug: string
  name: string
  description: string
  createdAt: string
  updatedAt: string
}

export interface Run {
  id: string
  projectId: string
  triggerKind: string
  title: string
  summary: string
  status: RunStatus
  errorMessage: string | null
  createdAt: string
  updatedAt: string
  startedAt: string | null
  completedAt: string | null
}

export interface Artifact {
  id: string
  projectId: string
  runId: string
  kind: string
  title: string
  storageKey: string
  storageProvider: string
  byteLength: number
  createdAt: string
}

export interface Event {
  id: string
  projectId: string
  runId: string | null
  level: EventLevel
  type: string
  message: string
  source: EventSource
  provider: string | null
  metadata: Record<string, unknown>
  createdAt: string
}

export const RUN_STATUS_TRANSITIONS: Record<RunStatus, RunStatus[]> = {
  queued: ["running", "failed"],
  running: ["completed", "failed"],
  completed: [],
  failed: [],
}

export function canTransitionRunStatus(
  from: RunStatus,
  to: RunStatus,
): boolean {
  return RUN_STATUS_TRANSITIONS[from].includes(to)
}

export function assertRunTransition(from: RunStatus, to: RunStatus): void {
  if (!canTransitionRunStatus(from, to)) {
    throw new Error(`Invalid run status transition: ${from} -> ${to}`)
  }
}
