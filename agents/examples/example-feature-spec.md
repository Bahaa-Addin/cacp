# Example Feature Spec

## Initiative
Task run timeline

## Problem
Users need to understand what happened during an agent run without reading raw logs.

## Target User
Technical beta user monitoring structured coding-agent workflows.

## Goals
- show timeline states
- expose task and provider transitions
- make failure points visible

## Non-Goals
- advanced analytics
- custom dashboards

## Beta Scope
- event timeline in project UI
- run/task filtering
- error summary

## Acceptance Criteria
- [ ] user can view a run timeline
- [ ] failed task shows readable reason
- [ ] event list links to related task/artifact
