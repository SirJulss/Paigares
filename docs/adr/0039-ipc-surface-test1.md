# ADR-0039: The IPC surface of Test 1

**Status:** Accepted for desktop. Supersedes only the command list of [ADR-0017](0017-no-local-http.md); the rule of ADR-0017 (no HTTP server in the apps) and SP-IPC-ANDROID stay open.

**Date:** 2026-12-13

**Deciders:** SirJulss and the build

## Context

ADR-0017 names two commands, `call` and `subscribe`, and moves large data in chunks of 256 KB. Test 1 sends strokes as binary batches (`PGIB`) with a call frame (`PGC1`), many times a minute, and must not encode them as JSON or base64 on the way. The first contract draft added `call_b64` for platforms where Tauri cannot carry a raw body; review removed it, because no Test 1 platform needs it.

## Decision

- The surface is four Tauri commands: `call` (JSON in and out), `call_bin` (a call frame as raw bytes in, JSON or raw bytes out), `subscribe(topics, channel)` and `unsubscribe(id)`. `crates/app` allows exactly these four in its capability file, which `tests/capabilities.rs` checks.
- `call_bin` also accepts the frame as a JSON number array, because that is what Tauri's postMessage fallback sends when the custom protocol fails.
- The core runs on its own thread. The command decodes only the frame, queues the call and awaits the answer, so neither the main thread nor the WebView waits for the disk.
- Sessions and subscriptions end when their window closes or reloads.
- The `pg://` scheme and the 256-KB upload chunks are not part of Test 1 and stay as ADR-0017 has them.
- Android waits for SP-IPC-ANDROID. If raw bodies fail there, the postMessage fallback and, later, bundled batches or a Kotlin channel apply, as in ADR-0017's fallback.

## Options considered

- **`call` and `subscribe` only** (ADR-0017): strokes would travel as JSON or base64.
- **`call_b64` for platforms without raw bodies:** dropped; nothing in Test 1 needs it.
- **Four commands** (chosen).

## Consequences

- Raw bodies are unverified on WebKitGTK. Event delivery over a real Tauri `Channel` is untested; the mock runtime covers only the commands (`docs/core/README.md`).
- Every change to this surface needs `/security-review` (ADR-0017).
- A fresh agent still has to review the IPC with `/code-review high` and `/security-review`.

## Links

- [ADR-0017](0017-no-local-http.md)
- [`docs/api/test1.md`](../api/test1.md), [`crates/app/src/lib.rs`](../../crates/app/src/lib.rs)
