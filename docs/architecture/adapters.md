# Adapter Design

## Goal
Keep all external providers replaceable.

## Required beta adapters
- ModelProviderPort
- RepoPort
- ExecutionPort
- NotificationPort
- ArtifactStoragePort
- ObservabilityPort

## Adapter rules
- no provider SDKs in core domain
- capability detection required
- graceful degradation required
- fake/local implementation required
- contract tests required
