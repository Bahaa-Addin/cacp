import path from "node:path"
import { fileURLToPath } from "node:url"
import { defineConfig } from "vitest/config"

const rootDirectory = path.dirname(fileURLToPath(import.meta.url))

export default defineConfig({
  resolve: {
    conditions: ["development", "node", "import", "default"],
    alias: {
      "@cacp/config": path.join(rootDirectory, "packages/config/src/index.ts"),
      "@cacp/domain": path.join(rootDirectory, "packages/domain/src/index.ts"),
      "@cacp/observability": path.join(
        rootDirectory,
        "packages/observability/src/index.ts",
      ),
      "@cacp/orchestration": path.join(
        rootDirectory,
        "packages/orchestration/src/index.ts",
      ),
      "@cacp/adapters": path.join(
        rootDirectory,
        "packages/adapters/src/index.ts",
      ),
      "@cacp/testing": path.join(
        rootDirectory,
        "packages/testing/src/index.ts",
      ),
    },
  },
  test: {
    environment: "node",
    include: ["packages/**/*.test.ts", "tests/**/*.test.ts"],
  },
})
