# ADR-0004: Stroke format

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

0.3 stored points as JSON at 19.9 bytes per point. A stroke has to keep pressure, tilt and time (for audio later), survive fuzzing, and stay readable by every later version.

## Decision

Binary stroke format v1 in `paigares-ink`:

| Part | Encoding |
| --- | --- |
| Header | version `0x01`; flags for pressure, tilt, time per point, times measured, clock corrected and input kind; tool; render profile |
| Colour, width | ink ids 0 to 7 (6 = teal, 0.3 imports only), highlighter 16 to 20, 255 = custom colour; width as u16 in 0.01 page units |
| Time, points | uLEB128: t0 in ms at pen-down, duration, 1 to 65,535 points |
| Values | zigzag LEB128 in quanta of 0.05 units (about 0.0105 mm), pressure in 10 bits, tilt, then deltas as columns, dt in 0.5 ms |

- Strokes are immutable values. Recolouring, moving and scaling live in separate maps (`ink_style`, `ink_xf`).
- Raw points are stored; smoothing happens at render time.
- The decoder rejects every deviation: a wrong version, reserved bits, n = 0 or above 65,535, over-long LEB128, coordinates out of range, Σdt off the duration by more than 1 ms, trailing bytes. It is a fuzz target.

## Consequences

- A stroke costs a 20 to 28 byte header plus 4 to 6 bytes per point. SP-LORO checks ≤ 6 bytes per point in a 100-page course.
- Audio can come later without a migration (ADR-0030).
- Another encoding needs a new version byte; v1 strokes stay readable.

## Links

- [Plan: Architektur › Datenmodell und Speicher (Strich v1)](../plan.md)
- [Architecture §4.3](../design/architecture.md)
- [Research: ink](../design/research/ink.md)
- [Research: current](../design/research/current.md)
