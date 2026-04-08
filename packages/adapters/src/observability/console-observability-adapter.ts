import type { Event } from "@cacp/domain"
import { formatStructuredEvent } from "@cacp/observability"
import type { ObservabilityPort, ProviderCapabilities } from "../ports.js"

export class ConsoleObservabilityAdapter implements ObservabilityPort {
  constructor(private readonly providerLabel = "console-json") {}

  capabilities(): ProviderCapabilities {
    return {
      provider: this.providerLabel,
      mode: "local",
      features: ["structured-json-logs"],
    }
  }

  async emit(event: Event): Promise<void> {
    console.log(formatStructuredEvent(event))
  }
}
