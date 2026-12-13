# @paigares/ink

Pen input and the ink engine (architecture §3, §10, §11): framework-free TypeScript around the
`paigares-ink` crate compiled to WASM. Interfaces only for now.

- `src/input/types.ts`: `InputSource` (DOM pointer events, the GTK helper on Linux, the Android
  plugin), `InputSink`, `PenBatch` and `TouchBatch` with their sample layouts.
- `src/engine.ts`: `InkEngine` and its types: page layout, deltas from the core, pen presets, the
  viewport and the events the UI listens to.

Rules the implementation keeps: while the pen is down the engine neither calls the core nor
writes to the DOM; the live layer draws only the last 32 points per event; finished ink lives in
512 px tiles painted by a worker; nothing runs while idle. This package imports no Svelte, and
only `src/input/` may import `@tauri-apps/api` (`eslint.config.js`).
