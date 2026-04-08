import { buildApiServer } from "./app.js"
import { createApiContext, disposeApiContext } from "./context.js"

async function main() {
  const context = await createApiContext()
  const app = await buildApiServer(context)

  const close = async () => {
    await app.close()
    await disposeApiContext(context)
  }

  process.on("SIGINT", () => {
    void close().finally(() => process.exit(0))
  })
  process.on("SIGTERM", () => {
    void close().finally(() => process.exit(0))
  })

  try {
    await app.listen({
      host: "0.0.0.0",
      port: context.env.apiPort,
    })
  } catch (error) {
    app.log.error(error)
    await close()
    process.exitCode = 1
  }
}

main()
