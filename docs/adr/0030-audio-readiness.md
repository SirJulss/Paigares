# ADR-0030: Audio readiness

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The owner did not choose audio recording, but adding it later must not need a migration.

## Decision

- Every stroke keeps its start time and duration, and its points keep their time (ADR-0004).
- The item kind `audio` is reserved.
- v1 records no audio.

## Consequences

- Unknown item kinds render as "made with a newer version" and are never deleted, so a later audio feature stays compatible with older apps.

## Links

- [Plan: Umfang (Audio-Aufnahme: später)](../plan.md)
- [Architecture §4.3, §4.4](../design/architecture.md)
