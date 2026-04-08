import path from "node:path"
import { fileURLToPath } from "node:url"
import providerDefaultsJson from "../../../config/defaults/providers.json" with {
  type: "json",
}

export interface ProviderDefaults {
  modelProviderDefault: string
  repoProviderDefault: string
  executionProviderDefault: string
  artifactStorageDefault: string
  notificationProviderDefault: string
}

export interface AppEnv {
  nodeEnv: string
  webPort: number
  apiPort: number
  workerPort: number
  webOrigin: string
  apiBaseUrl: string
  workerBaseUrl: string
  databaseUrl: string
  objectStorageEndpoint: string
  objectStorageBucket: string
  objectStorageRegion: string
  objectStorageAccessKey: string
  objectStorageSecretKey: string
  objectStorageForcePathStyle: boolean
  artifactStorageMode: "auto" | "filesystem" | "s3"
  localArtifactsDir: string
  workerPollIntervalMs: number
  modelProvider: string
  repoProvider: string
  executionProvider: string
  notificationProvider: string
  observabilityProvider: string
}

export const providerDefaults = providerDefaultsJson as ProviderDefaults

function parseNumber(value: string | undefined, fallback: number): number {
  const parsed = Number.parseInt(value ?? "", 10)
  return Number.isFinite(parsed) ? parsed : fallback
}

function parseBoolean(value: string | undefined, fallback: boolean): boolean {
  if (value === undefined) {
    return fallback
  }

  return value === "true"
}

function parseArtifactStorageMode(
  value: string | undefined,
): AppEnv["artifactStorageMode"] {
  if (value === "filesystem" || value === "s3") {
    return value
  }

  return "auto"
}

export function resolveRepoRoot(): string {
  const currentFile = fileURLToPath(import.meta.url)
  return path.resolve(path.dirname(currentFile), "../../../")
}

export function resolveFromRepoRoot(...segments: string[]): string {
  return path.join(resolveRepoRoot(), ...segments)
}

export function loadAppEnv(env: NodeJS.ProcessEnv = process.env): AppEnv {
  const webPort = parseNumber(env.WEB_PORT, 3000)
  const apiPort = parseNumber(env.API_PORT, 4001)
  const workerPort = parseNumber(env.WORKER_PORT, 4002)

  return {
    nodeEnv: env.NODE_ENV ?? "development",
    webPort,
    apiPort,
    workerPort,
    webOrigin: env.WEB_ORIGIN ?? `http://localhost:${webPort}`,
    apiBaseUrl: env.API_BASE_URL ?? `http://localhost:${apiPort}`,
    workerBaseUrl: env.WORKER_BASE_URL ?? `http://localhost:${workerPort}`,
    databaseUrl:
      env.DATABASE_URL ?? "postgres://postgres:postgres@localhost:5432/cacp",
    objectStorageEndpoint:
      env.OBJECT_STORAGE_ENDPOINT ?? "http://localhost:9000",
    objectStorageBucket: env.OBJECT_STORAGE_BUCKET ?? "cacp-local",
    objectStorageRegion: env.OBJECT_STORAGE_REGION ?? "us-east-1",
    objectStorageAccessKey: env.OBJECT_STORAGE_ACCESS_KEY ?? "minioadmin",
    objectStorageSecretKey: env.OBJECT_STORAGE_SECRET_KEY ?? "minioadmin",
    objectStorageForcePathStyle: parseBoolean(
      env.OBJECT_STORAGE_FORCE_PATH_STYLE,
      true,
    ),
    artifactStorageMode: parseArtifactStorageMode(env.ARTIFACT_STORAGE_MODE),
    localArtifactsDir: resolveFromRepoRoot(
      env.LOCAL_ARTIFACTS_DIR ?? "data/local/artifacts",
    ),
    workerPollIntervalMs: parseNumber(env.WORKER_POLL_INTERVAL_MS, 2000),
    modelProvider: env.MODEL_PROVIDER ?? providerDefaults.modelProviderDefault,
    repoProvider: env.REPO_PROVIDER ?? providerDefaults.repoProviderDefault,
    executionProvider:
      env.EXECUTION_PROVIDER ?? providerDefaults.executionProviderDefault,
    notificationProvider:
      env.NOTIFICATION_PROVIDER ?? providerDefaults.notificationProviderDefault,
    observabilityProvider: env.OBSERVABILITY_PROVIDER ?? "database-and-console",
  }
}
