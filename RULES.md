# RULES.md

## Architecture Rules
- External providers must be accessed through ports/adapters.
- Core domain packages must not import provider SDKs directly.
- Long-running and retryable work belongs in worker jobs.
- Run/task lifecycle transitions must be centralized and explicit.

## Code Rules
- Use strict typing at module boundaries.
- Validate untrusted inputs and external responses.
- Prefer simple, readable code over clever abstraction.
- No silent fallback behavior; degraded behavior must be visible in logs/events.

## Review Rules
- Every PR/change must reference a task or spec.
- Every adapter change must include contract coverage.
- Every behavior change must note test and docs impact.

## Dependency Rules
- Prefer boring, proven, maintained libraries.
- Every new dependency requires justification and replacement-cost awareness.
- Avoid niche dependencies in critical product paths.

## Migration Rules
- Schema changes require a migration plan.
- Breaking contract changes require version notes and rollout guidance.
- Data-destructive changes require explicit signoff.

## Documentation Rules
- Update SPEC.md when scope or behavior materially changes.
- Update DECISIONS.md when architecture changes.
- Update HANDOFF.md for non-trivial in-flight work.
- Update QA.md when critical flow coverage changes.

## Release Rules
- No release without smoke coverage for critical beta flows.
- No release without rollback basics.
- No release with unresolved critical path defects.

## Observability Rules
- Every run must emit structured events.
- Failures must be queryable by run, task, and provider.
- Cost-sensitive calls should record usage metadata where available.

## Prompt / Agent Safety Rules
- Do not fabricate requirements, secrets, or provider capabilities.
- Do not perform destructive actions without an explicit approved path.
- Do not bypass architecture boundaries for convenience.
- When uncertain, escalate with options and trade-offs.

## Escalation Rules
Escalate immediately when:
- requirements are materially unclear
- a new integration boundary is needed
- security/privacy impact is non-trivial
- production data may be at risk
- acceptance criteria conflict with architecture rules
