import { resolveMigrationsDirectory, runSqlMigrations } from "@cacp/adapters"
import { loadAppEnv } from "@cacp/config"
import { Pool } from "pg"

async function main() {
  const env = loadAppEnv()
  const pool = new Pool({ connectionString: env.databaseUrl })

  try {
    const applied = await runSqlMigrations(pool, resolveMigrationsDirectory())
    if (applied.length === 0) {
      console.log("No new migrations to apply.")
      return
    }

    for (const version of applied) {
      console.log(`Applied migration ${version}`)
    }
  } finally {
    await pool.end()
  }
}

main().catch((error) => {
  console.error("Failed to run migrations", error)
  process.exitCode = 1
})
