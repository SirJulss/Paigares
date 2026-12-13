# ADR-0033: Offline web (later)

**Status:** Accepted (built in v1.1)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The iPad uses the web UI. Working offline in a browser needs a service worker and the core running in the browser.

## Decision

- A `WorkerBackend` that runs the core as wasm32 in a worker with SQLite on OPFS; the UI stays unchanged.
- Planned for v1.1 as the offline web app for the iPad.
- From M0 on, `core --features web` builds for wasm32 in every PR, so this step needs no re-architecture.

## Consequences

- Until then the browser keeps an IndexedDB outbox of unsent changes (ADR-0009).
- Service workers need HTTPS, which `tailscale serve` provides.

## Links

- [Plan: Umfang; Geräte und Rollen](../plan.md)
- [Architecture §3, §14](../design/architecture.md)
- [Research: sync](../design/research/sync.md)
