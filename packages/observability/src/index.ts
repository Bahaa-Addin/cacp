import { randomUUID } from "node:crypto"
import type { Event, EventLevel, EventSource } from "@cacp/domain"

export interface DomainEventInput {
  projectId: string
  runId?: string | null
  level?: EventLevel
  type: string
  message: string
  source: EventSource
  provider?: string | null
  metadata?: Record<string, unknown>
}

export function createDomainEvent(input: DomainEventInput): Event {
  return {
    id: randomUUID(),
    projectId: input.projectId,
    runId: input.runId ?? null,
    level: input.level ?? "info",
    type: input.type,
    message: input.message,
    source: input.source,
    provider: input.provider ?? null,
    metadata: input.metadata ?? {},
    createdAt: new Date().toISOString(),
  }
}

export function formatStructuredEvent(event: Event): string {
  return JSON.stringify({
    timestamp: event.createdAt,
    level: event.level,
    type: event.type,
    source: event.source,
    projectId: event.projectId,
    runId: event.runId,
    provider: event.provider,
    message: event.message,
    metadata: event.metadata,
  })
}

export function errorMetadata(error: unknown): Record<string, unknown> {
  if (error instanceof Error) {
    return {
      name: error.name,
      message: error.message,
    }
  }

  return {
    message: String(error),
  }
}
