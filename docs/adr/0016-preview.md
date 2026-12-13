# ADR-0016: Preview

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The typeset view (Reinschrift) must never wait for TeX, and it must look like the export.

## Decision

- One AST (`export::assemble`) feeds the preview and every writer: LaTeX and Typst in v1, Markdown and Anki in v1.1.
- The preview renders maths with KaTeX 0.19.1 (`trust: false`, fonts loaded on demand) and diagrams with an own SVG builder.
- Diagrams are graph JSON with three renderers: SVG, TikZ and Mermaid (v1.1).
- Tapping a Reinschrift block shows its strokes within 100 ms.

## Consequences

- KaTeX's accepted LaTeX subset is the reading dialect. KaTeX errors are underlined with a solid line and go into the check list.
- No CeTZ, because it is LGPL-3.0.

## Links

- [Plan: Zielbild (P2); Architektur › Erkennung, Satz und Export](../plan.md)
- [Architecture §9](../design/architecture.md)
- [Research: stem](../design/research/stem.md)
