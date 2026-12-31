# HANDOFF.md

## Initiative / Task
TASK-001 / Bootstrap first runnable CACP beta monorepo

## Current State
The repo now boots as a runnable three-app monorepo with shared packages, SQL migrations, adapter-based storage and observability, and a thin demo-run workflow from web to API to worker.

## What Changed
- Added a Next.js dashboard, Fastify API, and separate worker runtime with real root scripts
- Added shared domain, orchestration, config, observability, adapters, and testing packages
- Added Postgres schema migrations, local compose infra, demo artifact generation, and structured event recording
- Synced root docs to the implemented stack and next-step task state

## Files / Modules Touched
- `apps/web`, `apps/api`, `apps/worker`
- `packages/domain`, `packages/orchestration`, `packages/config`, `packages/observability`, `packages/adapters`, `packages/testing`
- `infra/compose`, `infra/migrations`, `infra/scripts`
- root operating files and core docs

## Tests
### Completed
- `pnpm lint`
- `pnpm typecheck`
- `pnpm build`
- `pnpm test`

### Pending
- Full Docker-backed smoke run of `pnpm infra:up`, `pnpm db:migrate`, and `pnpm dev` in an environment with a running Docker daemon

## Risks / Warnings
- The current environment did not have a running Docker daemon, so compose-backed infra could not be started here.
- Queue handoff is still Postgres polling and should be treated as the bootstrap path, not the final execution architecture.

## Open Questions
- Which real execution adapter should replace the fake worker path first?
- Which provider defaults should unblock `TASK-010` for real beta integrations?

## Recommended Next Actions
1. Execute the local infra smoke flow on a machine with Docker running.
2. Move into `TASK-002` to deepen provider contracts and capability modeling.
3. Replace the fake execution path with the first real adapter behind the same worker boundary.

## Verification Notes
1. Run `pnpm install`
2. Start Docker, then run `pnpm infra:up` and `pnpm db:migrate`
3. Run `pnpm dev` and open `http://localhost:3000`
4. Trigger a demo run and confirm the worker health endpoint plus dashboard state update

---

# Be9 handoff (2026-12-31)
- Works: core rules, importer, CLI, terminal view and desktop app. Run `cargo test` in `be9/`, and `cargo test -p be9-desktop` for the app.
- Not proven yet: telling or starting a real Claude Code, Codex, T3 Code or Orca session; Codex, T3 Code and Orca reading was written from their source and docs, not from live data.
- Next: run it against real sessions, fix what the formats show, then package a signed macOS app.
