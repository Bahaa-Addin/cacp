import type { AppEnv } from "@cacp/config"
import type { ArtifactStoragePort, ProviderCapabilities } from "../ports.js"
import { FilesystemArtifactStorageAdapter } from "./filesystem-artifact-storage.js"
import { S3CompatibleArtifactStorageAdapter } from "./s3-compatible-artifact-storage.js"

class ResilientArtifactStorageAdapter implements ArtifactStoragePort {
  constructor(
    private readonly primary: ArtifactStoragePort,
    private readonly fallback: ArtifactStoragePort,
  ) {}

  capabilities(): ProviderCapabilities {
    return this.primary.capabilities()
  }

  async put(input: {
    key: string
    body: string | Buffer
    contentType: string
  }): Promise<{ key: string; provider: string; byteLength: number }> {
    try {
      return await this.primary.put(input)
    } catch (error) {
      console.warn(
        "Primary artifact storage failed, falling back to filesystem storage.",
        error,
      )
      return this.fallback.put(input)
    }
  }

  async get(input: { key: string }): Promise<{
    body: Buffer
    contentType: string
    provider: string
  }> {
    try {
      return await this.primary.get(input)
    } catch {
      return this.fallback.get(input)
    }
  }
}

export function buildArtifactStorageAdapter(env: AppEnv): ArtifactStoragePort {
  const fallback = new FilesystemArtifactStorageAdapter(env.localArtifactsDir)

  if (env.artifactStorageMode === "filesystem") {
    return fallback
  }

  const primary = new S3CompatibleArtifactStorageAdapter(env)
  return new ResilientArtifactStorageAdapter(primary, fallback)
}
