import { mkdtemp, rm } from "node:fs/promises"
import os from "node:os"
import path from "node:path"
import {
  FakeExecutionAdapter,
  FilesystemArtifactStorageAdapter,
  MemoryObservabilityAdapter,
} from "@cacp/adapters"
import { createDomainEvent } from "@cacp/observability"
import { describe, expect, it } from "vitest"

describe("adapter contracts", () => {
  it("stores and retrieves artifacts through the filesystem adapter", async () => {
    const tempDirectory = await mkdtemp(
      path.join(os.tmpdir(), "cacp-artifacts-"),
    )
    const adapter = new FilesystemArtifactStorageAdapter(tempDirectory)

    try {
      const stored = await adapter.put({
        key: "runs/demo/handoff.md",
        body: "# demo",
        contentType: "text/markdown",
      })
      const restored = await adapter.get({ key: stored.key })

      expect(stored.provider).toBe("filesystem")
      expect(restored.body.toString("utf8")).toBe("# demo")
      expect(restored.contentType).toBe("text/markdown")
    } finally {
      await rm(tempDirectory, { force: true, recursive: true })
    }
  })

  it("captures structured events through the observability adapter", async () => {
    const adapter = new MemoryObservabilityAdapter()
    const event = createDomainEvent({
      projectId: "demo-project",
      runId: "run-1",
      type: "run.completed",
      message: "Run completed",
      source: "worker",
    })

    await adapter.emit(event)

    expect(adapter.events).toHaveLength(1)
    expect(adapter.events[0]?.type).toBe("run.completed")
    expect(adapter.events[0]?.projectId).toBe("demo-project")
  })

  it("keeps the fake execution adapter on the declared contract", async () => {
    const adapter = new FakeExecutionAdapter()
    const result = await adapter.run({
      command: "demo-run",
      cwd: "/tmp/cacp",
    })

    expect(adapter.capabilities().features).toContain("stdout")
    expect(result.exitCode).toBe(0)
    expect(result.stdout).toContain("demo-run")
  })
})
