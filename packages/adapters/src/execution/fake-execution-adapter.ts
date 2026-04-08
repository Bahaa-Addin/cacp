import type { ExecutionPort, ProviderCapabilities } from "../ports.js"

export class FakeExecutionAdapter implements ExecutionPort {
  capabilities(): ProviderCapabilities {
    return {
      provider: "fake-execution",
      mode: "fake",
      features: ["stdout", "exit-code"],
    }
  }

  async run(input: { command: string; cwd?: string }): Promise<{
    stdout: string
    stderr: string
    exitCode: number
  }> {
    return {
      stdout: `Executed ${input.command}${input.cwd ? ` in ${input.cwd}` : ""}`,
      stderr: "",
      exitCode: 0,
    }
  }
}
