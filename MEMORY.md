# MEMORY.md

## Product Truths
- CACP is a control plane for coding-agent workflows.
- The beta prioritizes shipping speed, operational clarity, and replaceable integrations.
- The product must be easy to explain publicly.
- The first runnable demo should show visible runs, artifacts, and events rather than generic chat output.

## Architecture Truths
- Beta architecture is a modular monolith with a separate worker runtime.
- All external systems are accessed through adapters.
- Core domain objects include projects, runs, tasks, artifacts, memory, decisions, approvals, and releases.
- The bootstrap stack is Next.js web, Fastify API, Node worker, Postgres, and MinIO with filesystem fallback.
- The current worker handoff uses Postgres polling and is intentionally temporary.

## Workflow Truths
- Work starts from specs and tasks, not freeform prompting alone.
- Humans stay in the loop for approval-worthy transitions.
- Every meaningful workflow should leave behind an inspectable trail.
- The seeded demo project is the first local trust-building artifact for the control plane.

## Integration Truths
- Avoid mandatory paid APIs in the default path unless clearly justified.
- Use provider contracts and capability detection.
- Favor low-friction and replaceable defaults.
- Fake/local adapters are acceptable in bootstrap paths when they preserve the port shape and keep replacement cheap.

## Known Risks
- Overbuilding orchestration before beta validation
- Too many integrations too early
- Weak failure UX undermining trust
- Documentation drift between product and execution
- Local infra availability can block full smoke validation if Docker is unavailable

## User Feedback Signals
- [date] [source] [signal]
- [date] [source] [signal]

## Bug / Incident Learnings
- [date] [issue] [root cause] [preventive action]

## Avoid / Reject List
- microservices for beta
- marketplace complexity for beta
- enterprise-grade RBAC before product validation
- speculative standards not required by actual system needs
