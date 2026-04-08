# CODEX.md

## Purpose

This file tells Codex how to operate in the `Bahaa-Addin/cacp` repository every time it works here.

CACP is a **Coding Agent Control Plane** beta product. This repository is not a generic demo app. It is the operational foundation for a serious beta launch of a control plane that manages coding-agent workflows with strong defaults, clear observability, replaceable integrations, and human-in-the-loop governance.

This file is intentionally opinionated. It exists to reduce drift, reduce setup friction, and keep Codex aligned with the product and architecture direction.

---

## Prime Directive

Optimize for **shipping a robust beta quickly**.

When making trade-offs, prefer:
1. shipping over abstraction
2. modularity over coupling
3. boring reliability over novelty
4. clear docs over hidden context
5. replaceable integrations over vendor lock-in
6. traceable execution over magic
7. smallest viable implementation over platform overbuild

Do not turn this repo into a speculative framework.

---

## What CACP Is

CACP is a control plane for coding-agent workflows.

The product should help users:
- define project operating files and constraints
- run structured coding-agent workflows
- observe run/task execution
- store artifacts and decisions
- route approvals to humans when needed
- keep integrations replaceable
- turn work into release-ready and blog-ready outputs

The beta should feel:
- serious
- explainable
- operationally simple
- easy to demo
- easy to evolve later

---

## What CACP Is Not Yet

For beta, do **not** drift into:
- microservices
- enterprise-grade RBAC
- billing systems
- plugin marketplace complexity
- generalized workflow platforms
- broad integration matrices
- advanced multi-tenant enterprise architecture
- speculative standards and protocols not justified by actual product needs

If you think one of these is needed, document the reason first and treat it as a deliberate decision, not a casual addition.

---

## Mandatory Reading Order Before Meaningful Work

Before starting any non-trivial task, read these files in this order if they exist:

1. `README.md`
2. `ARCHITECTURE_PACKAGE.md`
3. `ARCHITECTURE.md`
4. `AGENTS.md`
5. `RULES.md`
6. `SPEC.md`
7. `TASKS.md`
8. `DECISIONS.md`
9. `MEMORY.md`
10. `QA.md`
11. relevant files in `docs/`, `agents/`, `packages/`, and `apps/`

If a task touches a specific area, also read the nearest local instruction files and module docs in that area first.

---

## Repository Operating Assumptions

Assume this repo follows these product and architecture decisions unless a more recent decision explicitly replaces them:

- beta architecture is a **modular monolith**
- long-running work is handled by a **separate worker runtime**
- all external systems are accessed through **ports/adapters**
- the product is **spec-driven**
- runs, tasks, artifacts, decisions, approvals, and memory are **first-class domain objects**
- observability is a **product feature**, not just backend plumbing
- developer experience and content/storytelling matter from day one

---

## Expected Repository Shape

The intended repository shape is:

- `apps/web` — user-facing control plane UI
- `apps/api` — application API and core backend surface
- `apps/worker` — async jobs and execution runtime
- `apps/docs` — docs site / public-facing docs assets
- `packages/domain` — core entities and domain rules
- `packages/orchestration` — run/task orchestration engine
- `packages/adapters` — provider integrations
- `packages/agent-os` — operating files, memory, skills, templates
- `packages/observability` — events, logs, metrics helpers
- `packages/testing` — shared testing harnesses and fixtures
- `docs/` — product, architecture, launch, ADRs, ops
- `agents/` — prompts, templates, examples, reusable skills

If the repo has not yet reached this structure, build toward it incrementally without unnecessary ceremony.

---

## Codex Working Mode in This Repo

When working in this repo, behave like a **staff-level repo operator**, not a code generator.

That means:
- understand the task in product context
- inspect the current state before editing
- make small, coherent, reviewable changes
- update docs when behavior or architecture changes
- run relevant checks
- leave behind a clear handoff

Do not dump large patches without understanding the surrounding architecture.

---

## Task Execution Standard

For each meaningful task:

1. Read context
2. Summarize the goal in repo terms
3. Inspect touched modules/files
4. Identify the smallest viable change
5. Implement the change
6. Add or update tests at the correct layer
7. Update docs and operational files if required
8. Run validation
9. Produce a concise handoff / summary

If the task is ambiguous, resolve the ambiguity using the repo’s architecture and beta principles rather than asking the product to become more complex.

---

## File Update Rules

### Update `SPEC.md` when:
- feature scope changes
- goals/non-goals shift
- acceptance criteria change
- implementation meaningfully affects user behavior

### Update `TASKS.md` when:
- new work items are introduced
- task state changes
- blockers are discovered
- a meaningful task is completed

### Update `DECISIONS.md` when:
- architecture direction changes
- a major dependency or integration choice is made
- a new enduring pattern is adopted
- a previously accepted trade-off is reversed

### Update `MEMORY.md` when:
- a stable product or architecture truth emerges
- repeated user feedback signals appear
- a bug or release learning should survive beyond the current session

### Update `HANDOFF.md` when:
- the work is non-trivial
- another engineer/agent will likely continue from here
- verification is incomplete
- risks or next steps need to be preserved

### Update `QA.md` when:
- critical flow coverage changes
- release gates change
- testing strategy changes for an important area

### Update `CHANGELOG.md` when:
- user-visible behavior changes
- a meaningful internal milestone is reached
- the change should be visible in release/readiness tracking

Do not leave product, architecture, and implementation out of sync.

---

## Architecture Rules

These rules are mandatory unless an explicit documented decision changes them.

### 1. Keep the core domain clean
Core domain code must not directly depend on provider SDKs or provider-specific assumptions.

### 2. Use adapters for external systems
Anything external should sit behind a port/adapter boundary. This includes:
- model providers
- repo/VCS providers
- execution backends
- artifact storage
- notification systems
- observability sinks

### 3. Prefer modular monolith boundaries
Do not split services early. Use clear package/module boundaries first.

### 4. Put long-running work in the worker
Anything that is async, retryable, or long-running should be routed through the worker/runtime path unless there is a very good reason not to.

### 5. Make observability explicit
Important actions should emit structured logs/events. Failures should be easy to trace.

### 6. Use capability-aware integrations
Do not assume all providers support the same features. Expose and respect capability differences.

### 7. Design graceful degradation
Missing optional provider capabilities should degrade cleanly rather than break the product outright.

---

## Coding Rules

- Prefer TypeScript-first, strict, explicit code
- Prefer simple functions/modules over overly clever abstractions
- Avoid “framework inside the product” behavior
- Use descriptive naming
- Centralize state transitions and shared contracts
- Validate boundary inputs
- Avoid silent failures
- Avoid hidden retries
- Keep error messages operationally useful
- Keep patches small when possible

Do not add a new abstraction unless it pays for itself immediately in clarity, safety, or replaceability.

---

## Dependency Rules

Before adding a dependency, ask:
- Is it truly needed?
- Is it boring and maintained?
- Is it easy to replace later?
- Is it solving a real beta problem, not an imagined v3 problem?

Prefer:
- well-supported libraries
- small surfaces
- infrastructure the team can actually operate

Avoid:
- trendy but fragile packages
- deep framework lock-in where a simple module would do
- dependencies that force product direction prematurely

If you add a new dependency, document the reason in the PR or handoff, and add a decision entry if the dependency affects architecture meaningfully.

---

## Integration Strategy Rules

Do not assume a giant integration matrix.

The beta should only support the integration domains that are truly justified:
- model provider
- repo provider
- execution environment
- artifact storage
- notifications/approvals
- observability sink

Default path:
- one practical real adapter per necessary domain
- one fake/mock per adapter domain for local development
- config-driven replacement
- contract tests for adapter behavior

Do not build integration breadth before proving the depth path works.

---

## Data and Domain Rules

Treat these as core domain candidates:
- Workspace
- Project
- Run
- RunStep
- Task
- Artifact
- Decision
- MemoryEntry
- IntegrationConnection
- ApprovalRequest
- Release
- Event

Domain rules belong in the domain layer.
Provider-specific translation belongs in adapters.
Persistence logic should not blur the business boundaries unnecessarily.

Keep initial service boundaries in-process unless the scale and operational load justify extraction.

---

## UX and Product Rules

When working on UI or user flows:

- optimize for trust and clarity
- make runs and tasks understandable
- make approvals explicit
- make failures readable
- make next actions obvious
- prefer a control-plane feel over a chat-app feel

The UI should communicate:
- what is happening
- what happened
- what failed
- what needs approval
- what artifact was produced
- what the operator can do next

Do not hide operational state behind vague labels.

---

## Testing Rules

Use the smallest effective layer, but do test.

Preferred testing pyramid:
- unit tests for core logic
- integration tests for module interactions
- contract tests for adapters
- e2e tests for critical user journeys
- smoke tests for release validation

Whenever you modify:
- core state transitions
- adapter contracts
- critical flows
- persistence behavior
- release paths

you should add or update tests.

If the repo defines exact commands, run them.
If not, run the most relevant available checks and say what remains unverified.

---

## Validation Rules

Before considering work complete:

1. run relevant lint/typecheck/tests if available
2. verify the changed flow manually where practical
3. inspect for docs drift
4. inspect for architecture drift
5. confirm no obvious dead code or placeholder assumptions were added

If a check cannot be run, say so explicitly and explain why.

---

## Documentation Rules

Documentation is part of the product in this repo.

You should update docs when:
- architecture changes
- a new module or pattern is introduced
- a user-facing flow changes
- an adapter is added
- an operational procedure changes
- a feature becomes part of launch narrative

At minimum, keep these aligned:
- `README.md`
- `ARCHITECTURE.md`
- `SPEC.md`
- `TASKS.md`
- `DECISIONS.md`
- `QA.md`
- `HANDOFF.md`

---

## Release and Git Rules

If you are operating in an environment where git commits are expected:
- keep changes coherent
- do not rewrite existing history
- leave the worktree understandable
- prefer one clean task-aligned commit over noisy fragmentation unless the environment dictates otherwise

If automated checks or pre-commit hooks exist, make a best effort to run and satisfy them.

Do not create unnecessary branches unless the task environment specifically expects them.

---

## Approval and Escalation Rules

Escalate or slow down when:
- the task implies a major architectural shift
- a migration could risk data integrity
- a provider choice could create lock-in
- a requirement conflicts with existing decisions
- the task suggests overbuilding beyond beta needs
- security/privacy implications appear
- the repo lacks enough context to make a durable decision safely

When escalating, provide:
- the issue
- the realistic options
- the recommended option
- the beta trade-off

---

## How to Handle Ambiguity

If a task is under-specified, choose the path that best matches all of the following:
- modular monolith beta architecture
- adapter-based integration strategy
- speed to first launch
- low operational complexity
- good developer ergonomics
- strong public explainability

Do not solve ambiguity by adding more platform than the product currently needs.

---

## How to Handle New Features

For a new feature:
1. clarify whether it is truly in beta scope
2. add or update the spec
3. define acceptance criteria
4. identify touched modules
5. implement the thinnest vertical slice
6. add observability
7. add tests
8. update docs
9. capture any durable decisions

Favor thin vertical slices over horizontally broad scaffolding.

---

## How to Handle Adapters

For a new adapter:
1. define or confirm the internal port
2. declare provider capabilities
3. implement the adapter
4. implement a fake/mock version for local use if appropriate
5. add contract tests
6. document config and caveats
7. verify graceful degradation

Do not let provider-specific details leak into unrelated modules.

---

## How to Handle Bugs

For bug work:
1. reproduce the issue
2. identify the failing layer
3. fix the smallest true cause
4. add regression coverage
5. document learning if it affects future work
6. update handoff or memory if the bug reveals a durable pattern

Avoid speculative rewrites during bug fixes unless the root cause truly demands it.

---

## How to Handle Content and Positioning Work

This product is intentionally bloggable.

When making architectural or feature choices, prefer choices that are:
- easy to explain publicly
- credible at beta stage
- demonstrable in screenshots and docs
- useful in launch posts and comparisons

Strong narrative themes for this repo:
- control plane for coding agents
- spec-driven execution over prompt chaos
- replaceable integrations
- observable runs and decisions
- human-in-the-loop governance
- beta architecture that is serious without being overbuilt

---

## Preferred Deliverable Style

Unless told otherwise, produce:
- small coherent changes
- updated docs where needed
- relevant tests
- a concise summary
- any follow-up tasks or risks

For larger efforts, leave behind:
- updated `TASKS.md`
- updated `HANDOFF.md`
- updated `DECISIONS.md` if architecture changed

---

## Done Criteria

A task is considered done when:
- the requested change is implemented
- acceptance criteria are satisfied or clearly addressed
- relevant tests are added/updated/run where possible
- relevant docs are updated
- risks and follow-ups are called out
- the result matches beta priorities and architecture rules

---

## Quick Start Instruction for Codex

When beginning work in this repo, start with this internal checklist:

1. Read `ARCHITECTURE_PACKAGE.md`, `AGENTS.md`, `RULES.md`, `SPEC.md`, `TASKS.md`, `DECISIONS.md`, `MEMORY.md`, and `QA.md`
2. Inspect the current repository shape
3. Identify the smallest viable next slice
4. Implement it in alignment with the modular-monolith + worker + adapter model
5. Add or update tests and docs
6. Leave a clean summary and handoff

---

## Final Standing Instruction

Build **CACP beta** as a **modular, observable, spec-driven coding-agent control plane**.

Do not optimize for theoretical completeness.
Do not optimize for enterprise theater.
Do not optimize for architecture vanity.

Optimize for:
- first useful launch
- operational trust
- replaceable integrations
- fast iteration
- durable product clarity
