# SPEC.md

## Initiative
Bootstrap the first runnable CACP beta monorepo skeleton

## Problem
The repository started as a document-first scaffold with placeholder workspace folders and no runnable application path. That blocks local demos, makes architecture drift easier, and prevents real validation of the control-plane shape.

## Target User
Technical founders, staff/principal engineers, and devtools builders evaluating CACP as a control plane for coding-agent workflows.

## User Need
They need to boot the repo locally, see a control-plane dashboard, trigger a structured run, and observe the API/worker split with artifacts and events instead of reading only architecture documents.

## Goals
- provide a runnable web, api, and worker skeleton
- preserve modular-monolith plus worker boundaries from day one
- validate adapter-based storage, observability, and execution seams with a thin end-to-end slice

## Non-Goals
- real provider integrations beyond fake/local adapters
- durable queue infrastructure beyond Postgres polling
- full approvals, releases, or multi-step workflow graphs in this bootstrap pass

## Beta Scope
In scope:
- Next.js control-plane shell with dashboard data and a demo-run action
- Fastify API for health, dashboard, run lookup, and demo-run creation
- worker polling loop that claims a queued run, writes an artifact, and records events
Out of scope:
- real GitHub/OpenAI/notification provider wiring
- enterprise controls, billing, or platformized workflow abstraction

## User Flow
1. Operator opens the web dashboard and sees the seeded demo workspace plus infra state.
2. Operator starts a demo run from the dashboard.
3. API creates a queued run and records the queue event.
4. Worker claims the run, writes an artifact, records completion events, and the dashboard reflects the latest state.

## Functional Requirements
- the repo must expose runnable `web`, `api`, and `worker` applications with root scripts for bootstrapping
- the API must seed the demo project, expose dashboard and run queries, and enqueue a demo run without executing it inline
- the worker must process queued runs through adapters and persist artifact metadata plus events

## Technical Approach
### Domain Impact
- introduce typed `Project`, `Run`, `Artifact`, `Event`, and `RunStatus` domain primitives

### UI/API Impact
- add a control-plane dashboard plus the initial four API routes required for the runnable slice

### Data Impact
- add initial Postgres tables for projects, runs, artifacts, and events with SQL migrations

### Adapter / Integration Impact
- add thin ports and local/fake adapters for execution, repo, notifications, observability, and artifact storage

### Observability Impact
- every run lifecycle step must emit a structured event and a console sink event

## Acceptance Criteria
- [x] repo structure exists as runnable workspaces and shared packages
- [x] local bootstrap instructions and scripts are documented
- [x] a demo run can be queued, claimed by the worker, and completed with artifact + event records

## Risks
- Docker or local infra availability may block full end-to-end smoke validation on some machines
- Postgres polling is intentionally thin and will need a stronger queue model if concurrency grows

## Open Questions
- which real execution and repo adapters should replace the fake bootstrap path first
- whether approvals should be inserted before external execution or before artifact publication in the next slice

## Release Notes Preview
CACP beta now boots as a runnable control-plane skeleton with a Next.js dashboard, a Fastify API, and a separate worker runtime. Teams can trigger a demo run locally, watch the worker pick it up, inspect structured events, and validate the adapter-driven architecture instead of working from repo scaffolding alone.
