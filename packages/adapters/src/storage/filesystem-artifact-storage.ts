import { mkdir, readFile, writeFile } from "node:fs/promises"
import path from "node:path"
import type { ArtifactStoragePort, ProviderCapabilities } from "../ports.js"

function normalizeKey(key: string): string {
  return key.replace(/^\/+/, "")
}

export class FilesystemArtifactStorageAdapter implements ArtifactStoragePort {
  constructor(private readonly rootDirectory: string) {}

  capabilities(): ProviderCapabilities {
    return {
      provider: "filesystem",
      mode: "local",
      features: ["put", "get", "sidecar-metadata"],
    }
  }

  async put(input: {
    key: string
    body: string | Buffer
    contentType: string
  }): Promise<{ key: string; provider: string; byteLength: number }> {
    const key = normalizeKey(input.key)
    const filePath = path.join(this.rootDirectory, key)
    const metaPath = `${filePath}.meta.json`
    const payload =
      typeof input.body === "string" ? Buffer.from(input.body) : input.body

    await mkdir(path.dirname(filePath), { recursive: true })
    await writeFile(filePath, payload)
    await writeFile(
      metaPath,
      JSON.stringify(
        {
          contentType: input.contentType,
        },
        null,
        2,
      ),
    )

    return {
      key,
      provider: this.capabilities().provider,
      byteLength: payload.byteLength,
    }
  }

  async get(input: { key: string }): Promise<{
    body: Buffer
    contentType: string
    provider: string
  }> {
    const key = normalizeKey(input.key)
    const filePath = path.join(this.rootDirectory, key)
    const metaPath = `${filePath}.meta.json`

    const [body, metadataRaw] = await Promise.all([
      readFile(filePath),
      readFile(metaPath, "utf8"),
    ])

    const metadata = JSON.parse(metadataRaw) as { contentType?: string }
    return {
      body,
      contentType: metadata.contentType ?? "application/octet-stream",
      provider: this.capabilities().provider,
    }
  }
}
