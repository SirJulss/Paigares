# ADR-0048: `tiny-skia` for the reader's crops and the PNG export

**Status:** Accepted

**Date:** 2026-12-20

**Deciders:** SirJulss and the build

## Context

Test 3 reads handwriting with a model and exports pages as PNG (plan "Erkennung, Satz und Export" step 2, `docs/api/test3.md` §3). Both need the strokes as pixels. The plan wants the crops drawn from the same outline as the screen, black on white, so the model reads what the person sees; architecture §8 and the plan's table name tiny-skia 0.12.0 for it. The outline is a closed path of quadratic curves (`paigares_ink::pipeline::outline_path`), filled with the nonzero rule. Drawing it well needs an anti-aliased path filler with quadratic curves, alpha and a multiply blend for highlighters, plus a PNG encoder. The standard library has none of these, and the 0.3 importer's small rasteriser (plan, 15.12.2026) only stamps round pens without anti-aliasing, which is enough to compare two images but not for a model or a printout.

## Decision

`paigares-geom` gets the module `raster` behind the cargo feature `raster`, on tiny-skia 0.12.0 with the features `std`, `simd` and `png-format` (no default features). It draws each stroke's outline into a `Pixmap` at a given scale and clip, in two palettes: black on white without pencil and highlighters for recognition, and the light ink set of the exports with highlighters multiplied under the ink. `paigares-recognize` turns the feature on for its crops; the export enables it for PNG where it builds natively. The wasm32 build of `geom` never enables it, so the browser core has no rasteriser and the segmentation kernel stays free of it.

## Options considered

- **tiny-skia** (chosen): a pure Rust port of a Skia subset, BSD-3-Clause, no unsafe system libraries. Its own dependencies are small and permissive: `tiny-skia-path` (BSD-3-Clause), `strict-num` (MIT), `arrayref` (BSD-2-Clause), `arrayvec`, `bytemuck`, `cfg-if`, `log` and `png` (already in the tree through Tauri). Anti-aliasing, quadratic curves, the nonzero rule, opacity and blend modes match what the canvas does on screen.
- **Our own scanline filler:** curves, anti-aliasing, alpha compositing and PNG output are a few thousand lines to write and keep right; the screen-equal look is exactly where a library does better.
- **The 0.3 importer's rasteriser:** no anti-aliasing and no curves; fine for its image comparison, too coarse for a model and a printout.
- **Drawing in the web view** (0.3's `raster.js`): the server reads without a web view, and the core must make crops on every device the same way.

## Consequences

- Need: crops and PNG pages with the screen's outline, on every native device and the server.
- Updates: the workspace pins `tiny-skia` once; Dependabot moves it. A new version can change anti-aliasing at the edges, which changes crop pixels but not region hashes (they hash strokes, not pixels), so stored readings stay valid. A change that alters how crops look to a model raises `CROP_POLICY`.
- Failures: a view that is empty, not finite or larger than 64 MP draws nothing and returns `None`; an unknown render profile has no outline and is skipped, as on screen.
- Compatibility: Linux, Windows, macOS, Android and the server image. The `simd` feature uses SSE2 or NEON where present and a scalar path elsewhere; output is identical from run to run on one machine. Crop pixels may differ in the last bit between CPU families, which no stored data depends on.

## Links

- Plan "Erkennung, Satz und Export", table "Architektur" (Raster, PDF)
- [Architecture §8](../design/architecture.md)
- [ADR-0003](0003-ink-engine.md) (one outline pipeline for screen, tiles, PDFs and crops)
