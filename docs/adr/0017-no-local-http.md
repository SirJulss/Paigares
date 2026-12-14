# ADR-0017: No local HTTP

**Status:** Proposed (decided after SP-IPC-ANDROID); the command list is partly superseded by [ADR-0039](0039-ipc-surface-test1.md)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

0.3 ran an HTTP server inside the app that trusted any loopback peer, so other local programs could read the notes. Tauri's IPC on Android carries no request body, so large payloads need another path.

## Decision

- No HTTP server in the apps. The UI reaches the core through Tauri IPC (`call`, `subscribe`) and a GET-only `pg://` scheme that serves only the app's own webview.
- Large data crosses IPC in chunks (`UploadChunk` calls of 256 KB); Rust reads picked files itself.
- A strict CSP (the plan's app policy; the web UI uses the same with `connect-src 'self'`), Tauri capabilities without shell, the data directory at 0700 or app-private on Android.

The rule itself is not in question. SP-IPC-ANDROID decides how strokes and files cross the IPC boundary on Android.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-IPC-ANDROID (2 days) | A stroke call p95 ≤ 3 ms, a 256-KB chunk ≤ 30 ms; a 200-MB PDF and a 100-page course together with the camera stay within budget row 8 | Bundle strokes, a Kotlin channel for files, compact the history |

## Consequences

- SP-PEN-LINUX's Chromium fallback would be the only exception; it needs the owner's approval and a security review (ADR-0002).
- Every IPC change gets a `/security-review`.

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Sicherheit; Meilensteine (SP-IPC-ANDROID)](../plan.md)
- [Architecture §6.5, §12, §16 (S4)](../design/architecture.md)
- [Research: current](../design/research/current.md)
- [Spike registry](../spikes.md)
