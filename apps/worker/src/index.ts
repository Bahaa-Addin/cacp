import { createServer } from "node:http"
import {
  createWorkerContext,
  createWorkerState,
  disposeWorkerContext,
  runWorkerCycle,
} from "./worker.js"

async function main() {
  const context = await createWorkerContext()
  const state = createWorkerState()

  const timer = setInterval(() => {
    void runWorkerCycle(context, state)
  }, context.env.workerPollIntervalMs)

  void runWorkerCycle(context, state)

  const server = createServer((request, response) => {
    if (request.url !== "/health") {
      response.statusCode = 404
      response.end("Not found")
      return
    }

    response.setHeader("content-type", "application/json")
    response.end(
      JSON.stringify({
        status: "ok",
        service: "worker",
        active: state.active,
        lastPollAt: state.lastPollAt,
        lastRunId: state.lastRunId,
        lastError: state.lastError,
        artifactStorage: context.artifactStorage.capabilities().provider,
      }),
    )
  })

  const close = async () => {
    clearInterval(timer)
    await new Promise<void>((resolve, reject) => {
      server.close((error) => {
        if (error) {
          reject(error)
          return
        }
        resolve()
      })
    })
    await disposeWorkerContext(context)
  }

  process.on("SIGINT", () => {
    void close().finally(() => process.exit(0))
  })
  process.on("SIGTERM", () => {
    void close().finally(() => process.exit(0))
  })

  server.listen(context.env.workerPort, "0.0.0.0")
}

main().catch((error) => {
  console.error("Worker failed to start", error)
  process.exitCode = 1
})
