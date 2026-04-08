import { InMemoryControlPlaneRepository, SpyEventSink } from "@cacp/testing"
import { describe, expect, it } from "vitest"
import {
  claimNextQueuedRun,
  completeDemoRun,
  failRun,
  queueDemoRun,
} from "./index.js"

describe("orchestration services", () => {
  it("queues and completes a demo run with an artifact", async () => {
    const repository = new InMemoryControlPlaneRepository()
    const observability = new SpyEventSink()

    const queuedRun = await queueDemoRun({ repository, observability })
    const runningRun = await claimNextQueuedRun({ repository, observability })

    expect(queuedRun.id).toBeTruthy()
    expect(runningRun?.status).toBe("running")
    if (!runningRun) {
      throw new Error("Expected a queued run to be claimed")
    }

    const completed = await completeDemoRun(
      { repository, observability },
      {
        run: runningRun,
        artifact: {
          projectId: runningRun?.projectId,
          runId: runningRun?.id,
          kind: "handoff",
          title: "Demo handoff",
          storageKey: `runs/${runningRun?.id}/handoff.md`,
          storageProvider: "filesystem",
          byteLength: 128,
        },
      },
    )

    expect(completed.run.status).toBe("completed")
    expect(completed.artifact.storageProvider).toBe("filesystem")
    expect(observability.events.map((event) => event.type)).toEqual([
      "run.queued",
      "run.started",
      "run.completed",
    ])
  })

  it("marks a running run as failed", async () => {
    const repository = new InMemoryControlPlaneRepository()
    const observability = new SpyEventSink()

    await queueDemoRun({ repository, observability })
    const runningRun = await claimNextQueuedRun({ repository, observability })
    if (!runningRun) {
      throw new Error("Expected a queued run to be claimed")
    }
    const failed = await failRun(
      { repository, observability },
      {
        run: runningRun,
        errorMessage: "Worker storage adapter failed",
      },
    )

    expect(failed.status).toBe("failed")
    expect(observability.events.at(-1)?.type).toBe("run.failed")
  })
})
