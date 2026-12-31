# CACP Beta Control Plane

This repository is the first runnable monorepo skeleton for **CACP (Coding Agent Control Plane)**.

## Be9
[`be9/`](be9/README.md) is the native control plane: a CLI, a terminal view and a desktop app over Claude Code, Codex, T3 Code and Orca. It runs on its own and shares no code with the skeleton below.

## What ships in this slice
- `apps/web`: Next.js control-plane dashboard on `http://localhost:3000`
- `apps/api`: Fastify API on `http://localhost:4001`
- `apps/worker`: separate Node worker runtime with health on `http://localhost:4002/health`
- shared TypeScript packages for domain, orchestration, config, observability, adapters, and testing
- local infra scaffolding for Postgres and MinIO
- a thin vertical slice that queues a demo run, lets the worker claim it, writes an artifact, and records structured events

## Current beta architecture
- modular monolith application split into `web`, `api`, and `worker`
- all external concerns accessed through adapters
- Postgres stores projects, runs, events, and artifact metadata
- MinIO is the local S3-compatible store, with filesystem fallback for artifacts in development
- the worker uses Postgres polling as the first queue handoff

## Quick start
1. `pnpm install`
2. Start Docker Desktop or another local Docker daemon
3. `pnpm infra:up`
4. `pnpm db:migrate`
5. `pnpm dev`

## Validation commands
- `pnpm lint`
- `pnpm typecheck`
- `pnpm build`
- `pnpm test`

`pnpm test` always runs unit and contract coverage. The Postgres-backed integration suites run when the local database stack is reachable and skip otherwise.

## Immediate next steps
1. define richer provider contracts and capability models in `TASK-002`
2. replace the fake execution path with the first real execution adapter
3. add approvals and release artifacts to the demo run path
