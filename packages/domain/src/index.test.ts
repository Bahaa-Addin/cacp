import { describe, expect, it } from "vitest"
import { assertRunTransition, canTransitionRunStatus } from "./index.js"

describe("run status transitions", () => {
  it("allows the supported lifecycle path", () => {
    expect(canTransitionRunStatus("queued", "running")).toBe(true)
    expect(canTransitionRunStatus("running", "completed")).toBe(true)
    expect(canTransitionRunStatus("running", "failed")).toBe(true)
  })

  it("blocks invalid jumps", () => {
    expect(canTransitionRunStatus("queued", "completed")).toBe(false)
    expect(() => assertRunTransition("queued", "completed")).toThrow(
      "Invalid run status transition: queued -> completed",
    )
  })
})
