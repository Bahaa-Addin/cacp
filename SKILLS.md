# SKILLS.md

## Purpose
This file defines reusable skills for humans and agents working inside the CACP repository.

## Skill Format
Each skill must define:
- purpose
- trigger
- inputs
- outputs
- workflow
- failure modes
- quality checklist

---

## Skill: write-spec
### Purpose
Turn an idea into an execution-ready beta spec.

### Trigger
A new feature, initiative, or architectural exploration is proposed.

### Inputs
- problem statement
- target user
- constraints
- relevant product context

### Outputs
- updated SPEC.md
- clarified acceptance criteria
- risks and non-goals

### Workflow
1. Identify user and problem
2. Separate goals from non-goals
3. Define beta scope
4. Note technical implications
5. Write concrete acceptance criteria
6. Record open questions

### Failure Modes
- vague user
- oversized scope
- missing non-goals

### Quality Checklist
- user is explicit
- scope is bounded
- acceptance criteria are testable

---

## Skill: implement-feature
### Purpose
Deliver the smallest viable change that satisfies an approved spec/task.

### Trigger
A scoped task is approved for execution.

### Inputs
- spec
- task
- architecture
- rules

### Outputs
- code
- tests
- docs updates
- handoff

### Workflow
1. Read relevant context
2. Inspect touched modules
3. Implement scoped change
4. Add or update tests
5. Update docs
6. Produce handoff note

### Failure Modes
- hidden dependency
- architecture drift
- incomplete verification

### Quality Checklist
- scoped correctly
- tested appropriately
- docs updated

---

## Skill: design-adapter
### Purpose
Introduce or modify an external provider integration safely.

### Trigger
A new provider or integration need is approved.

### Inputs
- port contract
- provider behavior
- configuration needs

### Outputs
- adapter implementation plan
- capability mapping
- fallback behavior
- contract tests

### Workflow
1. Confirm port contract
2. Identify provider capabilities and limitations
3. Map provider to internal model
4. Design fallback and degradation paths
5. Implement tests and fake adapter
6. Document config and caveats

### Failure Modes
- provider leakage into core domain
- weak error mapping
- no local-dev fake

### Quality Checklist
- contract preserved
- fallback documented
- tests in place

---

## Skill: write-tests
### Purpose
Add confidence at the correct layer.

### Trigger
A behavior or contract changes.

### Inputs
- implementation diff
- acceptance criteria
- critical flows

### Outputs
- unit/integration/contract/e2e tests as appropriate

### Workflow
1. Identify risk surface
2. Select test layer
3. Add focused tests
4. Verify edge cases
5. Update QA notes if needed

### Quality Checklist
- correct test layer
- clear assertions
- no redundant noise

---

## Skill: release-feature
### Purpose
Prepare a feature or batch of changes for safe beta release.

### Trigger
A feature is marked ready for rollout.

### Inputs
- changelog items
- QA status
- deployment context

### Outputs
- release notes
- release checklist
- rollback notes

### Workflow
1. Verify acceptance criteria and tests
2. Confirm docs are current
3. Run smoke flow
4. Prepare release notes
5. Confirm rollback basics
6. Hand off to release manager

### Quality Checklist
- release risk understood
- rollout path clear
- user-facing explanation ready
