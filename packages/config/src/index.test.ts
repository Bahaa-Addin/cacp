import { describe, expect, it } from "vitest"
import { loadAppEnv, providerDefaults } from "./index.js"

describe("config resolution", () => {
  it("uses local defaults and provider defaults", () => {
    const env = loadAppEnv({})

    expect(env.apiPort).toBe(4001)
    expect(env.workerPort).toBe(4002)
    expect(env.modelProvider).toBe(providerDefaults.modelProviderDefault)
    expect(env.repoProvider).toBe(providerDefaults.repoProviderDefault)
    expect(env.localArtifactsDir.endsWith("data/local/artifacts")).toBe(true)
  })

  it("respects explicit overrides", () => {
    const env = loadAppEnv({
      API_PORT: "4100",
      ARTIFACT_STORAGE_MODE: "filesystem",
      MODEL_PROVIDER: "fake-model",
    })

    expect(env.apiPort).toBe(4100)
    expect(env.artifactStorageMode).toBe("filesystem")
    expect(env.modelProvider).toBe("fake-model")
  })
})
