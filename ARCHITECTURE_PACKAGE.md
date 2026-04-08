# CACP Beta Architecture Package

## What this package is

This document is the single-file master blueprint for the first beta of **CACP (Coding Agent Control Plane)**.

It combines:
- product assumptions
- architecture direction
- codebase structure
- coding-agent operating system
- integration and adapter strategy
- execution milestones
- ready-to-use starter file guidance

It is meant to be the **one document a founder, architect, tech lead, or early engineer can read to understand what to build, what not to build yet, and how to ship the beta fast without boxing the product into bad early decisions**.

---

## Executive Summary

CACP should launch as a **modular control plane for coding-agent workflows**: a product that lets teams define operating files, trigger structured coding-agent runs, observe execution, govern approvals, store artifacts, and convert work into shippable outputs. For beta, the right architecture is a **modular monolith plus a separate worker runtime**, with external systems hidden behind **replaceable adapters**. This keeps the launch fast, the story clear, and the future flexible. The beta intentionally excludes microservices, billing, enterprise-grade RBAC, plugin-marketplace complexity, and broad integration breadth until real usage proves they are needed.

---

## Product Assumptions

### Assumptions
- CACP is a **control plane**, not a generic AI chat product.
- Users care about **repeatable coding-agent workflows**, not only one-off prompts.
- The beta audience is technical: staff/principal engineers, technical founders, devtools teams, and AI-native builders.
- The product needs to support workflows like:
  - idea → spec → tasks → implementation → review → release
  - issue → task routing → implementation → verification → merge
  - architecture change → decision → execution → handoff → content
- Product differentiation comes from:
  - workflow structure
  - observability
  - memory and decisions
  - replaceable integrations
  - human-in-the-loop governance

### Recommendations
- Make **runs**, **tasks**, **artifacts**, **decisions**, and **memory** first-class.
- Keep external integrations adapter-based from day one.
- Default to open-source-friendly or low-friction options where possible.
- Treat docs and operating files as part of the product, not just the repo.

---

## Architecture Principles

1. Ship the smallest useful beta quickly.
2. Prefer modular monolith over service sprawl.
3. Make provider replacement easy.
4. Keep the core domain clean and boring.
5. Make execution observable.
6. Keep humans in the loop at critical decisions.
7. Make local development excellent.
8. Avoid speculative complexity.
9. Use strong defaults but weak lock-in.
10. Preserve clear split points for v2.

---

## Recommended High-Level Architecture

### 1. Web App
Purpose:
- UI for projects, runs, tasks, artifacts, approvals, timeline, and release readiness.

Why it exists:
- CACP is a control plane. The UI is the governance and trust layer.

Beta scope:
- project/workspace dashboard
- run/task views
- artifact explorer
- approval inbox
- event timeline
- settings and integrations page

### 2. Backend / API
Purpose:
- central product API, orchestration command surface, state management.

Beta scope:
- auth/session
- workspace/project management
- run/task lifecycle
- integration config management
- artifact metadata
- approvals
- event queries
- release records

### 3. Worker Runtime
Purpose:
- long-running jobs:
  - agent execution
  - test execution
  - repo operations
  - artifact generation
  - notifications

Why:
- keeps API responsive and execution isolated.

### 4. Orchestration Engine
Purpose:
- converts commands into task graphs and managed run state transitions.

Beta recommendation:
- keep inside the application codebase, not as a separate distributed service.

### 5. Integration Layer
External domains justified for beta:
- model providers
- repo/VCS provider
- execution environment
- artifact storage
- notification delivery
- observability sink

Everything else is optional until validated.

### 6. Storage
- Postgres for structured state
- object storage for artifacts/logs
- optional Redis for queue/caching
- local filesystem fallback for development

---

## Text Diagram

```text
Web UI
  |
  v
API / App Layer
  |- Projects
  |- Runs / Tasks
  |- Artifacts
  |- Memory
  |- Decisions
  |- Releases
  |- Orchestration Engine
  |
  +--> Event Store
  +--> Postgres
  +--> Object Storage
  +--> Queue
            |
            v
        Worker Runtime
          |- skills execution
          |- agent/provider calls
          |- repo actions
          |- tests / verification
          |- notification dispatch
            |
            +--> Model Adapter(s)
            +--> Repo Adapter(s)
            +--> Execution Adapter(s)
            +--> Storage Adapter(s)
            +--> Notification Adapter(s)
            +--> Observability Adapter(s)
```

---

## Monorepo Structure

```text
cacp/
├─ apps/
│  ├─ web/
│  ├─ api/
│  ├─ worker/
│  └─ docs/
├─ packages/
│  ├─ domain/
│  ├─ orchestration/
│  ├─ adapters/
│  ├─ agent-os/
│  ├─ ui/
│  ├─ config/
│  ├─ observability/
│  ├─ sdk/
│  └─ testing/
├─ agents/
│  ├─ prompts/
│  ├─ skills/
│  ├─ templates/
│  └─ examples/
├─ docs/
│  ├─ architecture/
│  ├─ product/
│  ├─ operations/
│  ├─ launch/
│  └─ adr/
├─ infra/
│  ├─ docker/
│  ├─ compose/
│  ├─ migrations/
│  ├─ scripts/
│  └─ deploy/
├─ config/
├─ data/
├─ tests/
├─ AGENTS.md
├─ SPEC.md
├─ MEMORY.md
├─ RULES.md
├─ SKILLS.md
├─ HANDOFF.md
├─ ROADMAP.md
├─ DECISIONS.md
├─ ARCHITECTURE.md
├─ TASKS.md
├─ CHANGELOG.md
└─ QA.md
```

---

## Coding Agent Operating System

The repo should treat the following files as operational primitives:

- `AGENTS.md`
- `SPEC.md`
- `MEMORY.md`
- `RULES.md`
- `SKILLS.md`
- `HANDOFF.md`
- `ROADMAP.md`
- `DECISIONS.md`
- `ARCHITECTURE.md`
- `TASKS.md`
- `CHANGELOG.md`
- `QA.md`
- `agents/prompts/`
- `agents/templates/`
- `agents/examples/`

### Why these exist
They reduce prompt drift, improve handoffs, preserve durable context, and make the product explainable and repeatable.

### Ownership pattern
- Product Strategist: product framing and scope docs
- Solution Architect: architecture and decisions
- Tech Lead: tasks and sequencing
- Engineers: code, tests, adapter docs
- QA: QA and release risk
- Release Manager: handoff and release readiness

---

## Agent Roles

### Product Strategist
Mission:
- turn ambiguity into crisp, beta-appropriate scope

Outputs:
- problem framing
- PRD-lite
- priorities
- non-goals

### Solution Architect
Mission:
- define the system and defend long-term coherence without slowing launch

Outputs:
- architecture boundaries
- contracts
- decisions
- split points

### Tech Lead
Mission:
- convert specs into executable tasks and safe sequencing

Outputs:
- task plan
- dependencies
- technical cuts
- execution order

### Frontend Engineer
Mission:
- make the control plane feel trustworthy and understandable

### Backend Engineer
Mission:
- implement domain behavior, APIs, persistence, and state transitions

### Integration Engineer
Mission:
- build provider adapters without leaking provider assumptions inward

### Infra / DevOps Engineer
Mission:
- create a boring, reliable path from laptop to production

### QA Engineer
Mission:
- protect critical paths and launch confidence

### Technical Writer
Mission:
- convert architecture and feature behavior into useful docs

### Growth / Content Engineer
Mission:
- turn technical work into public explainers, launch posts, and product narratives

### Release Manager
Mission:
- own go/no-go, release checklist, rollback notes, and launch sequencing

---

## Integration Strategy

### What beta actually needs
1. Model provider integration
2. Repo/VCS integration
3. Execution environment integration
4. Artifact storage integration
5. Notifications / approvals integration
6. Observability sink integration

### What beta does not need yet
- broad enterprise SSO
- billing stack
- CRM and growth automation
- wide plugin marketplace
- deep third-party app ecosystems
- speculative vector DB or workflow engine choices

### Default approach
- define internal ports first
- implement one practical default adapter per area
- add fakes/mocks
- support graceful degradation
- keep config-driven replacement

---

## Adapter Design

Use ports and adapters / hexagonal boundaries.

Example internal contracts:

```ts
interface ModelProviderPort {
  generate(input: ModelRequest): Promise<ModelResponse>
  capabilities(): ProviderCapabilities
}

interface RepoPort {
  readFile(path: string): Promise<string>
  createBranch(input: CreateBranchInput): Promise<BranchRef>
  getDiff(input: DiffInput): Promise<DiffResult>
  commit(input: CommitInput): Promise<CommitRef>
}

interface ExecutionPort {
  run(input: CommandRunRequest): Promise<CommandRunResult>
  capabilities(): ExecutionCapabilities
}

interface NotificationPort {
  send(input: NotificationRequest): Promise<NotificationResult>
}

interface ArtifactStoragePort {
  put(input: PutArtifactRequest): Promise<ArtifactRef>
  get(input: GetArtifactRequest): Promise<ArtifactPayload>
}

interface ObservabilityPort {
  emit(event: DomainEvent): Promise<void>
}
```

### Adapter requirements
- capability detection
- graceful degradation
- fake/local implementations
- contract tests
- versioning notes
- no provider leakage into core domain

---

## Data Model

Core entities:
- Workspace
- Project
- Run
- RunStep
- Task
- Artifact
- MemoryEntry
- Decision
- IntegrationConnection
- ApprovalRequest
- Release
- Event

Core domain owns:
- workflow logic
- project state
- approvals
- artifacts metadata
- memory summaries
- decisions

Integration layer owns:
- provider clients
- auth handshakes
- provider-specific metadata
- retries/backoff
- webhook mapping

---

## Developer Experience

### Local Dev
- one command boot
- local fake adapters
- seed demo workspace
- env templates
- docker-compose for dependencies

### CI/CD
- lint
- typecheck
- unit tests
- integration tests
- contract tests
- build
- smoke
- preview deploys

### Environments
- local
- preview
- staging
- production

### Rollback
- previous deploy available
- migration guardrails
- feature flags for risky paths

---

## Milestones

### M0: Foundation
- repo skeleton
- CI
- local boot
- operating files
- architecture docs

### M1: Core Product Skeleton
- workspace/project
- runs/tasks
- timeline
- artifacts

### M2: Integrations and Adapters
- model
- repo
- execution
- storage
- notifications
- contract tests

### M3: Agent Workflow System
- skills
- memory
- decisions
- spec-to-task flow
- handoffs

### M4: UX Polish and Observability
- event visibility
- cost traces
- failure handling
- approval UX

### M5: Beta Launch Readiness
- smoke tests
- docs
- onboarding
- release checklist

### M6: Content and Positioning
- launch posts
- architecture explainers
- diagrams
- public narratives

---

## Six-Week Launch Plan

### Week 1
- repo and infra foundation
- operating files
- architecture package
- basic shell

### Week 2
- core models and UI shell
- project and run lifecycle basics

### Week 3
- adapter ports
- fake adapters
- first real provider path

### Week 4
- agent OS workflows
- memory and handoff
- spec-to-task execution

### Week 5
- observability
- approvals
- smoke coverage
- error handling

### Week 6
- docs
- onboarding
- polish
- beta launch assets

---

## Content and Positioning Support

Publicly explainable pieces:
- modular monolith for beta
- adapters for provider replacement
- spec-driven execution
- observable coding-agent runs
- human approvals and governance
- operating files as product primitives

Credible beta differentiators:
- not just prompts, but structured execution
- replaceable providers
- visible runs and artifacts
- docs and launch outputs built into the workflow

---

## Anti-Overengineering Notes

Do not add yet:
- microservices
- marketplace complexity
- enterprise-grade RBAC
- billing
- advanced analytics warehouse
- many providers per category
- broad workflow language/platformization

Smallest viable robust version:
- one project
- one structured run pipeline
- one default model path
- one repo path
- one execution path
- artifact storage
- timeline and logs
- approval step
- release and handoff artifacts

---

## Final Recommendation

### Recommended stack
- Next.js web app
- Node.js / TypeScript API
- Node.js worker
- Postgres
- S3-compatible object store
- optional Redis
- Docker Compose local stack

### Recommended adapter strategy
- interface-first
- capability-aware
- fakeable locally
- contract-tested
- provider-replaceable

### Recommended first-launch scope
- control plane UI
- project and run system
- basic agent OS files
- default adapters
- timeline/logs/artifacts
- approvals
- handoff and release outputs

### Top 10 decisions to lock immediately
1. Modular monolith for beta
2. Separate worker runtime
3. Adapter-only external integrations
4. Runs/tasks/artifacts as first-class
5. GitHub-first but Git-generic repo contract
6. OpenAI-compatible model path where practical
7. Postgres + object storage defaults
8. Structured event trail from day one
9. Spec/task/memory/decision files as operating system
10. Explicit deferral of enterprise/platform complexity
