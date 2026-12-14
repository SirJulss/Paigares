# ADR-0037: Ink live layer, tiles and the wasm interface

**Status:** Accepted. Supersedes only the live-layer rule and the tile sizing of [ADR-0003](0003-ink-engine.md); the rest of ADR-0003 stays in force.

**Date:** 2026-12-13

**Deciders:** SirJulss and the build

## Context

ADR-0003 says each pen event "redraws only the last ≤ 32 points" on the live layer, and that finished ink lives in 512-px tiles with pan and zoom as CSS transforms. Building the engine for Test 1 showed two things.

- A redraw of the last 32 points on a `desynchronized` canvas repaints the whole translucent stroke each event. The outline of a stroke is final everywhere except at its tip, so only the tip has to change.
- The app's CSP has no `connect-src 'self'` (plan, Sicherheit), so a `fetch` of a `.wasm` file is refused. The wasm interface also needs to be small: `wasm-bindgen` adds a CLI to pin and generated glue.

## Decision

- **The live layer draws each final piece once.** Per event, the pipeline emits the pieces of the outline that can no longer change (as `Path2D` commands) and the tip: the last one or two points plus the predicted point. The tip is redrawn each event; a final piece is drawn once and never again. A property test shows that the pieces drawn live are exactly the outline of the stored stroke, so nothing jumps when the pen lifts.
- **The perfect-freehand port is causal.** It has no taper, no simulated pressure and no rule that depends on the end of the stroke, and it fixes the pinch between two sharp corners in a row. Every difference from 1.2.3 is listed at the top of `crates/ink/src/outline.rs`. This is render profile 1 (ADR-0004); a change to any of its numbers needs profile 2.
- **Tiles are painted at the exact zoom.** During a zoom the old tiles stay and scale as a CSS transform. When the view has been quiet for 150 ms, tiles are painted at the current scale, snapped to device pixels, so they show 1:1. There are no √2 scale buckets and no polyline simplification. Tiles stay 512 device px, with the byte caps of ADR-0003.
- **The wasm module has raw exports, not `wasm-bindgen`.** `paigares-ink-wasm` exports 19 functions over two byte buffers. The module is built with plain `cargo build --target wasm32-unknown-unknown`. The crate sets `unsafe_code = "deny"` (the workspace says `forbid`) because `#[unsafe(no_mangle)]` is the only unsafe it uses.
- **The module is loaded from a generated `.js` file**, one character per byte in a string, not fetched, so the CSP stays as the plan has it. The tile worker receives the bytes from the main thread.

## Options considered

- **Redraw the last 32 points** (ADR-0003): simple, but it repaints a translucent stroke each event and costs more than the tip alone.
- **Draw each final piece once** (chosen): the work per event does not grow with the length of the stroke.
- **`wasm-bindgen`** (architecture §2): typed glue, but a pinned CLI and generated code for 19 byte-buffer functions.
- **Fetch the `.wasm` file:** needs `connect-src 'self'`, which the plan's CSP does not have.

## Consequences

- Budget row 1 on the build machine: p95 0.2 ms paced, p95 1.5 ms unpaced against 4 ms (`docs/budgets.md`).
- The module is 131,594 bytes built with the size-optimised `wasm-release` profile and ships as a 55 KB gzip chunk. With the app's 74 KB gzip the sum is about 129 KB, under the 150 KB ceiling of row 14.
- Render profile 1 is untuned on the owner's pen. After the first released stroke, any change needs profile 2.
- WebKitGTK support for OffscreenCanvas in workers and `desynchronized` is unverified; the main-thread fallback exists (SP-PEN-LINUX).

## Links

- [ADR-0003](0003-ink-engine.md), [ADR-0004](0004-stroke-format.md)
- [Engine notes](../ink/engine.md), [`crates/ink/README.md`](../../crates/ink/README.md)
