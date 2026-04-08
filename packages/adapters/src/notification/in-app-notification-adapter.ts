import type { NotificationPort, ProviderCapabilities } from "../ports.js"

export class InAppNotificationAdapter implements NotificationPort {
  readonly sent: Array<{ subject: string; body: string; channel: string }> = []

  capabilities(): ProviderCapabilities {
    return {
      provider: "in-app",
      mode: "local",
      features: ["notify"],
    }
  }

  async send(input: {
    subject: string
    body: string
    channel: "in-app"
  }): Promise<{ accepted: boolean; channel: string }> {
    this.sent.push(input)
    return {
      accepted: true,
      channel: input.channel,
    }
  }
}
