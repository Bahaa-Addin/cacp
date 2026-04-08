import { readFile } from "node:fs/promises"
import type { ProviderCapabilities, RepoPort } from "../ports.js"

export class LocalWorkspaceRepoAdapter implements RepoPort {
  capabilities(): ProviderCapabilities {
    return {
      provider: "local-workspace",
      mode: "local",
      features: ["read-file"],
    }
  }

  async readFile(filePath: string): Promise<string> {
    return readFile(filePath, "utf8")
  }
}
