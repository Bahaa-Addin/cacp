export interface ProjectSummary {
  id: string
  slug: string
  name: string
  description: string
}

export interface RunSummary {
  id: string
  title: string
  summary: string
  status: "queued" | "running" | "completed" | "failed"
  createdAt: string
  completedAt: string | null
}

export interface EventSummary {
  id: string
  type: string
  message: string
  source: "api" | "worker" | "system"
  level: "info" | "error"
  createdAt: string
}

export interface DashboardResponse {
  project: ProjectSummary | null
  runs: RunSummary[]
  events: EventSummary[]
  infra: {
    database: string
    worker: string
    artifactStorage: string
    queue: string
  }
  error?: string
}

const API_BASE_URL =
  process.env.NEXT_PUBLIC_API_BASE_URL ?? "http://localhost:4001"

export async function fetchDashboard(): Promise<DashboardResponse> {
  try {
    const response = await fetch(`${API_BASE_URL}/v1/dashboard`, {
      cache: "no-store",
    })

    if (!response.ok) {
      throw new Error(`API returned ${response.status}`)
    }

    return (await response.json()) as DashboardResponse
  } catch (error) {
    return {
      project: null,
      runs: [],
      events: [],
      infra: {
        database: "unreachable",
        worker: "unreachable",
        artifactStorage: "unknown",
        queue: "postgres-polling",
      },
      error: error instanceof Error ? error.message : "Unknown API error",
    }
  }
}

export async function createDemoRun(): Promise<void> {
  const response = await fetch(`${API_BASE_URL}/v1/runs/demo`, {
    method: "POST",
  })

  if (!response.ok) {
    throw new Error(`Failed to create demo run (${response.status})`)
  }
}
