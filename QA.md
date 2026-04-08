# QA.md

## Quality Strategy
The beta prioritizes confidence in the first control-plane flow over exhaustive platform coverage. Validation should prove that a run can be queued, claimed, observed, and completed with traceable artifacts.

## Test Layers
- Unit: domain logic and utilities
- Integration: module interactions and persistence flows
- Contract: adapter and provider contracts
- E2E: critical user journeys
- Smoke: release validation

## Critical Beta Flows
- seed the demo project
- create a run from the dashboard
- claim and execute the run in the worker
- generate/store artifact metadata and payload
- inspect run timeline through structured events
- validate health and dashboard responses

## Release Gates
- unit tests green
- contract tests green
- Postgres-backed integration tests green when infra is available
- smoke flows green
- rollback note documented
- changelog and handoff updated

## Bug Severity Guidance
- Critical: blocks core workflow or risks data integrity
- High: major feature unusable with workaround absent or weak
- Medium: degraded experience with workaround
- Low: cosmetic or edge-case issue

## Manual Exploratory Focus
- error states
- empty states
- cancellation/retry
- infra unavailable states
- degraded provider behavior

## Exit Criteria for Beta Launch
- first-run onboarding works
- one realistic workflow succeeds end-to-end
- failures are visible and understandable
- documentation is sufficient for guided early adopters

## Current validation notes
- `pnpm lint`, `pnpm typecheck`, `pnpm build`, and `pnpm test` are the baseline repo checks.
- DB-backed integration suites skip when the Postgres stack is not reachable, which keeps laptop validation useful without hiding the need for infra-backed smoke runs.
