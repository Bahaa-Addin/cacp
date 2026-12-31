# DECISIONS.md

## DEC-001: Use a Modular Monolith for Beta
- Date: 2026-04-08
- Status: Accepted

### Context
We need to ship fast, keep operations simple, and preserve future extraction options.

### Decision
Use one backend application with clearly separated domain modules plus a separate worker runtime for async/long-running work.

### Trade-Offs
Pros:
- faster delivery
- easier local development
- lower operational overhead
Cons:
- fewer independent scaling knobs
- boundaries rely on discipline

### Revisit Trigger
Revisit when throughput, team size, or deployment cadence creates sustained friction.

---

## DEC-002: Treat External Systems as Adapters
- Date: 2026-04-08
- Status: Accepted

### Context
CACP must avoid provider lock-in and preserve replaceability.

### Decision
All external systems (models, repos, execution environments, notifications, storage, observability sinks) are accessed through ports/adapters.

### Trade-Offs
Pros:
- replaceability
- easier testing
- cleaner domain
Cons:
- some upfront abstraction cost

### Revisit Trigger
Revisit only if an adapter boundary is proven artificial or costly.

---

## DEC-003: Make Specs, Tasks, Memory, and Decisions First-Class
- Date: 2026-04-08
- Status: Accepted

### Context
Coding-agent systems drift without structured operating artifacts.

### Decision
The repository and product both treat spec/task/memory/decision artifacts as first-class operating primitives.

### Trade-Offs
Pros:
- more reliable execution
- better observability
- easier handoff and content generation
Cons:
- requires discipline and updates

### Revisit Trigger
Revisit only if user behavior strongly rejects structured workflows.

---

## DEC-004: Anchor the Bootstrap on Next.js, Fastify, and a Separate Node Worker
- Date: 2026-04-08
- Status: Accepted

### Context
The repo needed a first runnable cut that matched the architecture package and could be demoed locally without inventing extra platform layers.

### Decision
Use:
- Next.js for `apps/web`
- Fastify for `apps/api`
- a separate Node/TypeScript worker runtime for `apps/worker`
- `pnpm` workspaces with shared TypeScript packages
- Vitest for tests and Biome for lint/format

### Trade-Offs
Pros:
- fast local bootstrap
- clear app/runtime boundaries
- boring, well-supported tooling
Cons:
- no advanced task runner or bundling abstraction yet
- node app packaging is still intentionally simple

### Revisit Trigger
Revisit if build orchestration, deployment shape, or frontend requirements materially outgrow this stack.

---

## DEC-005: Use Postgres Polling and MinIO-Backed Local Infra for the First Runnable Slice
- Date: 2026-04-08
- Status: Accepted

### Context
The first runnable slice needed real persisted state, a visible artifact path, and a separate worker handoff without adopting a heavier queue platform too early.

### Decision
Use:
- Postgres for projects, runs, artifacts, and events
- Postgres polling with `FOR UPDATE SKIP LOCKED` as the first queue handoff
- MinIO as the local S3-compatible store
- filesystem fallback for artifact payloads in development

### Trade-Offs
Pros:
- simple to operate locally
- validates the worker split and artifact boundary early
- keeps future queue/storage replacement possible
Cons:
- polling is not the final queue model
- full smoke validation depends on local Docker availability

### Revisit Trigger
Revisit when concurrency, retry complexity, or production readiness requires a durable queue backend or different object-storage strategy.

---

## DEC-006: Build Be9 as a Native Rust Workspace Beside the TypeScript Skeleton
- Date: 2026-12-31
- Status: Accepted

### Context
Be9 is the product direction for the control plane: a CLI, a terminal view and a GPUI desktop app over existing agent tools. GPUI is a Rust framework, and the product has to run on the person's machine, next to the agents, without Docker or a server.

### Decision
- `be9/` is a self-contained Cargo workspace in this repository.
- One core crate owns the plan, the append-only log and every judgment. Views only draw its snapshot.
- State is files in the project's `.be9/` folder. No database, no daemon.
- Judgments are fixed rules, never a model call.
- Agent tools sit behind one adapter trait.

### Trade-Offs
Pros:
- one source of truth for three front ends
- judgments are repeatable and explainable
- nothing to operate
Cons:
- two stacks in one repository
- GPUI is pre-1.0 and may break between releases
- reading agents' own session files depends on their formats

### Revisit Trigger
Revisit when teams need to share live state, or when the TypeScript skeleton is retired.
