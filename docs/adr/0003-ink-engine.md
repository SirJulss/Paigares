# ADR-0003: Ink engine

**Status:** Accepted; partly superseded by [ADR-0037](0037-ink-live-layer-and-tiles.md) (live layer, tiles)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

0.3 redrew strokes with quadratic cost, and a stroke changed its look when the pen lifted. The ink must look the same on screen, in PDFs and in the crops the models read, and the app may spend only 4 ms per pen event (budget row 1).

## Decision

- A framework-free TypeScript engine in `@paigares/ink` on top of the Rust crate `paigares-ink`, compiled to WASM.
- One pipeline for live ink, tiles, thumbnails, PDFs and model crops: raw samples, a 1€ filter on position, the pressure curve, a perfect-freehand outline (MIT port, notice kept), filled as `Path2D`.
- **Live layer:** a small `desynchronized` canvas; each event redraws only the last ≤ 32 points. While the pen is down, the UI does not call the core and does not write to the DOM; the only data coming in is the Linux helper's pen data over the Tauri channel.
- **Finished ink:** 512-px tiles drawn by a worker (OffscreenCanvas), capped at 24 MiB on phones and 48 MiB on desktops. Pan and zoom are CSS transforms. No timer and no animation frame run while idle.
- PDF pages are rendered by pdf.js in idle time, on Android through `PDFDataRangeTransport` in 256-KiB pieces.
- A uniform grid index in `paigares-ink` serves the eraser and the lasso.

## Options considered

- **One shared Rust geometry for every output** (chosen).
- **Separate renderers for screen and PDF** (0.3): their looks drift apart.
- **Native ink per platform:** kept only as the Android fallback of SP-INK-ANDROID (ADR-0002).

## Consequences

- Screen, PDF and crops share one outline, so recognition sees what the user sees.
- Smoothing happens at render time under a render profile (ADR-0004); improving it never changes stored strokes.
- Workers need OffscreenCanvas. Where it is missing (SP-PEN-LINUX checks WebKitGTK), the main thread renders in idle slices of at most 8 ms.

## Links

- [Plan: Architektur › Eingabe und Darstellung; Performance-Budgets rows 1, 2, 4, 12](../plan.md)
- [Architecture §2, §11](../design/architecture.md)
- [Research: ink](../design/research/ink.md)
