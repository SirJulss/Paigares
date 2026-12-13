# ADR-0027: Observability

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

No telemetry and no cloud services. Bugs still have to be found, and crash-free sessions are a release gate (≥ 99.5 %).

## Decision

- Local tracing spans (tracing-chrome 0.7.2; ATrace markers on Android) at the instrumentation points of the architecture.
- **Crash files:** a panic hook writes `crashes/crash-<ts>.json` with message, backtrace, version, OS and the last 200 tracing events, never note content. crash-handler 0.8.1 with minidumper 0.11.0 writes native minidumps. JS errors, CSP violations and frames over 200 ms go to the core. Android reads `getHistoricalProcessExitReasons` at every start.
- A local session counter for crash-free sessions.
- Reports reach the user's own home server only on request; its Diagnostics page groups them by stack hash.
- Server endpoints `/livez`, `/readyz` and `/metrics` (admin only).

## Consequences

- The weekly bug hunt starts with the crash folder.
- The lab keeps one `crash` issue per stack hash.

## Links

- [Plan: Qualität › Fehlersuche; Verifikation (Abnahme von 1.0)](../plan.md)
- [Architecture §13](../design/architecture.md)
- [Research: quality](../design/research/quality.md)
