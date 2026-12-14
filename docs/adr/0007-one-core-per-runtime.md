# ADR-0007: One core per runtime

**Status:** Accepted; the session model question is answered by [ADR-0038](0038-undo-journal-and-session-replicas.md)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

0.3 kept its state in a 1,668-line `app.js` and ran an HTTP server inside the app. 1.0 has to run the same logic in every app, on the home server and later in a browser worker.

## Decision

- One Rust core, `paigares-core`, holds data, logic and derived state. It runs in every Tauri app (device role), in the home server (hub role) and later as WASM in the browser (feature `web`).
- The Svelte UI is only a view. It reaches the core through the typed `Backend` interface: `TauriBackend` in the apps, `WsBackend` in the browser, `WorkerBackend` later (ADR-0033).
- Every feature is a `Command` or `Query` in `paigares-model` with a handler in `paigares-core`. `app` and `server` contain no business logic.
- Each window or browser tab is its own editing session with its own undo journal and Loro peer. Whether that is an undo origin on one replica or a replica per window is settled by SP-LORO in ADR-0006.
- `cargo xtask codegen --check` keeps the TypeScript types equal to the Rust types.

## Consequences

- Dependencies point downwards only: `ink → model → geom → doc → {store, sync, recognize, export} → core → {server, app}`. CI checks the crate graph, eslint checks the JS packages.
- `ink`, `model`, `geom`, `doc` and `core --features web` build for wasm32 in every PR, so the later offline web app needs no rework.
- Network code lives only in `sync`, `recognize` and `server`.

## Links

- [Plan: Architektur (introduction and module tree)](../plan.md)
- [Architecture §1, §3](../design/architecture.md)
- [Review: engineering](../design/reviews/engineering.md)
