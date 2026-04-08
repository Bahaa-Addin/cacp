import type { ModelProviderPort, ProviderCapabilities } from "../ports.js"

export class FakeModelProviderAdapter implements ModelProviderPort {
  capabilities(): ProviderCapabilities {
    return {
      provider: "fake-model",
      mode: "fake",
      features: ["generate"],
    }
  }

  async generate(input: { prompt: string; systemPrompt?: string }): Promise<{
    text: string
    usage?: { inputTokens?: number; outputTokens?: number }
  }> {
    return {
      text: `Demo response for prompt: ${input.prompt}`,
      usage: {
        inputTokens: input.prompt.length,
        outputTokens: 8,
      },
    }
  }
}
