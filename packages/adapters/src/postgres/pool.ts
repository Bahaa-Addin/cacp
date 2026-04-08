import type { AppEnv } from "@cacp/config"
import { Pool } from "pg"

export function createPgPool(env: AppEnv): Pool {
  return new Pool({
    connectionString: env.databaseUrl,
  })
}
