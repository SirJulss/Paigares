# ADR-0014: Segmentation

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Diagrams have to be recognised by their geometry first; a model that turns a whole image into TikZ in one step is not realistic. 0.3's `analysis.js` and the Mathboard geometry hold proven rules.

## Decision

- A deterministic kernel in `paigares-geom` with thresholds in units of the writing size S: lines, tables, shapes, graphs and block types (heading, paragraph, list, math, derivation, environments, table, code, pseudocode, diagram kinds, sketch). The strokes decide whether a region is a formula or text.
- Only `libm` for transcendental functions, integer quanta as input, ids break ties. A CI golden test requires identical output natively and on wasm32.
- Blocks are derived and never synced; corrections are synced and anchored (ADR-0011).
- 0.3 s after pen-up the analysis shows the structure with placeholders. Hold-to-snap and "Formen glätten" use the same shape fitting.
- Ported from 0.3: `analysis.js` and `vendor/mathboard-geom.js` (MIT, notice kept).

## Consequences

- Any machine derives the same blocks, so readings deduplicate.
- M5 gates the diagram quality: node F1 ≥ 0.95, edges and labels ≥ 0.90; analysis ≤ 30 ms on desktop and ≤ 100 ms on a phone.

## Links

- [Plan: Architektur › Erkennung, Satz und Export; Was die App kann › Vorlesungsinhalte; Übernahme aus 0.3](../plan.md)
- [Architecture §4.5, §8, §15](../design/architecture.md)
- [Research: lecture](../design/research/lecture.md)
