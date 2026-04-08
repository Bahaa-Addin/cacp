import type { Event } from "@cacp/domain"
import type { ObservabilityPort, ProviderCapabilities } from "../ports.js"

export class MemoryObservabilityAdapter implements ObservabilityPort {
  readonly events: Event[] = []

  capabilities(): ProviderCapabilities {
    return {
      provider: "memory-observability",
      mode: "fake",
      features: ["event-capture"],
    }
  }

  async emit(event: Event): Promise<void> {
    this.events.push(event)
  }
}
