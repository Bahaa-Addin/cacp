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
- Reading was run on a Mac with hundreds of real Claude Code, Codex and T3 Code sessions. That led to reading Codex's compressed sessions, longer waits for slow tools, and clearer reasons when one fails. No real Orca session of the project was there to read.
- Not proven yet: telling or starting a real session in any of the four tools.
- Mac binaries for both chips are built by the `be9` workflow (artifact `be9-mac`, not signed).
- Next: open the desktop app on real data, tell a real session, then package a signed macOS app.
