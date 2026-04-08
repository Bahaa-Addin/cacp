# ARCHITECTURE.md

## Overview
CACP beta is now bootstrapped as a runnable modular monolith with a separate worker runtime:
- `apps/web`: the operator-facing control plane
- `apps/api`: the command and query surface
- `apps/worker`: the long-running execution path

The system keeps external concerns behind adapters, persists structured state in Postgres, and stores artifact payloads through an artifact-storage adapter.

## Current runtime model
- Web reads dashboard data from the API and triggers demo runs through the API only.
- The API seeds the demo project, persists run state, exposes run queries, and never performs long-running work inline.
- The worker polls Postgres for queued runs, claims one run at a time, generates a demo artifact, and records completion or failure.
- Observability is explicit through structured event records plus a console sink adapter.

## Implemented package boundaries
- `packages/domain`: project, run, artifact, and event types plus run-status transition rules
- `packages/orchestration`: queue, claim, complete, and fail services around the control-plane lifecycle
- `packages/config`: typed environment loading and provider defaults
- `packages/observability`: event construction and formatting helpers
- `packages/adapters`: Postgres repository, artifact storage adapters, observability sink, and fake/local provider adapters
- `packages/testing`: in-memory repository helpers plus database reset utilities

## API surface
- `GET /health`
- `GET /v1/dashboard`
- `GET /v1/runs/:id`
- `POST /v1/runs/demo`

## Storage and queue model
- Postgres tables: `projects`, `runs`, `artifacts`, `events`
- MinIO is the default local S3-compatible target when available
- Filesystem artifact fallback remains available in development
- Queue handoff is currently Postgres polling with `FOR UPDATE SKIP LOCKED`

## Adapter boundaries in this slice
- model provider: fake model adapter only
- repo provider: local workspace file reader
- execution environment: fake execution adapter only
- notifications: in-app adapter only
- artifact storage: S3-compatible plus filesystem fallback
- observability sink: console JSON output

## Observability model
Every queued, started, completed, and failed run emits:
- a structured event row in Postgres
- a console-formatted structured event through the observability adapter

This keeps run history queryable in the product while preserving a clean sink boundary for future external observability providers.

## Deferred from this slice
- durable queue backend beyond Postgres polling
- real model, repo, execution, or notification providers
- approvals, releases, and richer workflow graphs
- service extraction or multi-tenant enterprise concerns
