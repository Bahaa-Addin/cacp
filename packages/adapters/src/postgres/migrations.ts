import { readdir, readFile } from "node:fs/promises"
import path from "node:path"
import { resolveFromRepoRoot } from "@cacp/config"
import type { Pool } from "pg"

export function resolveMigrationsDirectory(): string {
  return resolveFromRepoRoot("infra", "migrations")
}

export async function runSqlMigrations(
  pool: Pool,
  migrationsDirectory: string = resolveMigrationsDirectory(),
): Promise<string[]> {
  await pool.query(`
    CREATE TABLE IF NOT EXISTS schema_migrations (
      version TEXT PRIMARY KEY,
      applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
    )
  `)

  const directoryEntries = await readdir(migrationsDirectory)
  const migrationFiles = directoryEntries
    .filter((entry) => entry.endsWith(".sql"))
    .sort((left, right) => left.localeCompare(right))

  const appliedVersions = await pool
    .query<{ version: string }>("SELECT version FROM schema_migrations")
    .then((result) => new Set(result.rows.map((row) => row.version)))

  const appliedThisRun: string[] = []

  for (const fileName of migrationFiles) {
    if (appliedVersions.has(fileName)) {
      continue
    }

    const sql = await readFile(path.join(migrationsDirectory, fileName), "utf8")

    const client = await pool.connect()
    try {
      await client.query("BEGIN")
      await client.query(sql)
      await client.query(
        "INSERT INTO schema_migrations (version) VALUES ($1)",
        [fileName],
      )
      await client.query("COMMIT")
      appliedThisRun.push(fileName)
    } catch (error) {
      await client.query("ROLLBACK")
      throw error
    } finally {
      client.release()
    }
  }

  return appliedThisRun
}
