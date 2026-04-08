import type { Event } from "@cacp/domain"

export interface ProviderCapabilities {
  provider: string
  mode: "fake" | "local" | "external"
  features: string[]
}

export interface ModelProviderPort {
  generate(input: { prompt: string; systemPrompt?: string }): Promise<{
    text: string
    usage?: { inputTokens?: number; outputTokens?: number }
  }>
  capabilities(): ProviderCapabilities
}

export interface RepoPort {
  readFile(path: string): Promise<string>
  capabilities(): ProviderCapabilities
}

export interface ExecutionPort {
  run(input: { command: string; cwd?: string }): Promise<{
    stdout: string
    stderr: string
    exitCode: number
  }>
  capabilities(): ProviderCapabilities
}

export interface NotificationPort {
  send(input: { subject: string; body: string; channel: "in-app" }): Promise<{
    accepted: boolean
    channel: string
  }>
  capabilities(): ProviderCapabilities
}

export interface ArtifactStoragePort {
  put(input: {
    key: string
    body: string | Buffer
    contentType: string
  }): Promise<{
    key: string
    provider: string
    byteLength: number
  }>
  get(input: { key: string }): Promise<{
    body: Buffer
    contentType: string
    provider: string
  }>
  capabilities(): ProviderCapabilities
}

export interface ObservabilityPort {
  emit(event: Event): Promise<void>
  capabilities(): ProviderCapabilities
}
