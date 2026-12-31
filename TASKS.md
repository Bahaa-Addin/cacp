# TASKS.md

## Active
### TASK-002
- Title: Define integration ports
- Owner: Solution Architect / Integration Engineer
- Depends on: TASK-001
- Description: Deepen the bootstrap ports into richer internal contracts for model, repo, execution, storage, notifications, and observability.
- Acceptance Criteria:
  - [ ] ports drafted
  - [ ] capability model defined
  - [ ] contract test plan outlined

### TASK-003
- Title: Replace the fake execution path
- Owner: Backend Engineer / Integration Engineer
- Depends on: TASK-002
- Description: Replace the current fake execution adapter with the first real beta execution path while preserving the worker boundary.
- Acceptance Criteria:
  - [ ] execution adapter chosen and documented
  - [ ] worker uses the real adapter behind the same port
  - [ ] failure and observability behavior updated

### BE9-001
- Title: Prove Be9 against real agent sessions
- Description: Run `be9 doctor` where Claude Code, Codex, T3 Code and Orca are in use, then tell and start one session of each.
- Acceptance Criteria:
  - [ ] sessions and rounds match what each tool shows
  - [ ] an instruction reaches a session of each tool
  - [ ] a started task lands a judged round

## Blocked
### TASK-010
- Blocker: real provider choice not yet finalized
- Unblock path: confirm first beta provider defaults

## Completed
### TASK-001
- Outcome: Runnable web, api, worker, shared packages, migrations, local scripts, and operating-file sync completed.
- Date: 2026-04-08

### TASK-000
- Outcome: Initial architecture package and repo starter prepared
- Date: 2026-04-08
