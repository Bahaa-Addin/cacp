import {
  CreateBucketCommand,
  GetObjectCommand,
  HeadBucketCommand,
  PutObjectCommand,
  S3Client,
} from "@aws-sdk/client-s3"
import type { AppEnv } from "@cacp/config"
import type { ArtifactStoragePort, ProviderCapabilities } from "../ports.js"

async function toBuffer(body: unknown): Promise<Buffer> {
  if (body instanceof Uint8Array) {
    return Buffer.from(body)
  }

  if (body && typeof body === "object" && "transformToByteArray" in body) {
    const bytes = await (
      body as { transformToByteArray(): Promise<Uint8Array> }
    ).transformToByteArray()
    return Buffer.from(bytes)
  }

  const chunks: Uint8Array[] = []
  for await (const chunk of body as AsyncIterable<Uint8Array>) {
    chunks.push(chunk)
  }

  return Buffer.concat(chunks.map((chunk) => Buffer.from(chunk)))
}

export class S3CompatibleArtifactStorageAdapter implements ArtifactStoragePort {
  private readonly client: S3Client
  private bucketReady = false

  constructor(private readonly env: AppEnv) {
    this.client = new S3Client({
      endpoint: env.objectStorageEndpoint,
      region: env.objectStorageRegion,
      forcePathStyle: env.objectStorageForcePathStyle,
      credentials: {
        accessKeyId: env.objectStorageAccessKey,
        secretAccessKey: env.objectStorageSecretKey,
      },
    })
  }

  capabilities(): ProviderCapabilities {
    return {
      provider: "s3-compatible",
      mode: "external",
      features: ["put", "get", "bucket-bootstrap"],
    }
  }

  private async ensureBucket(): Promise<void> {
    if (this.bucketReady) {
      return
    }

    try {
      await this.client.send(
        new HeadBucketCommand({
          Bucket: this.env.objectStorageBucket,
        }),
      )
    } catch {
      await this.client.send(
        new CreateBucketCommand({
          Bucket: this.env.objectStorageBucket,
        }),
      )
    }

    this.bucketReady = true
  }

  async put(input: {
    key: string
    body: string | Buffer
    contentType: string
  }): Promise<{ key: string; provider: string; byteLength: number }> {
    await this.ensureBucket()
    const payload =
      typeof input.body === "string" ? Buffer.from(input.body) : input.body

    await this.client.send(
      new PutObjectCommand({
        Bucket: this.env.objectStorageBucket,
        Key: input.key,
        Body: payload,
        ContentType: input.contentType,
      }),
    )

    return {
      key: input.key,
      provider: this.capabilities().provider,
      byteLength: payload.byteLength,
    }
  }

  async get(input: { key: string }): Promise<{
    body: Buffer
    contentType: string
    provider: string
  }> {
    await this.ensureBucket()
    const response = await this.client.send(
      new GetObjectCommand({
        Bucket: this.env.objectStorageBucket,
        Key: input.key,
      }),
    )

    return {
      body: await toBuffer(response.Body),
      contentType: response.ContentType ?? "application/octet-stream",
      provider: this.capabilities().provider,
    }
  }
}
