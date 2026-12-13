# ADR-0020: Themes

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The owner wants the common themes such as Catppuccin and Gruvbox. 0.3 hard-coded its colours, and theme palettes do not meet contrast rules by themselves.

## Decision

- Three token levels: the palette (upstream raw values with licence, source and version), slots (the palette's role names; no colour is invented) and semantic tokens (the only ones components use).
- A resolver in `xtask` (`palette` 0.7.7) maps slots to tokens, runs the contrast gate, repairs with the next palette step or by OKLCH lightness and logs ΔL. It writes `themes.css` (one `[data-theme]` per variant) and `themes.json` for the canvas, the server and the export. No `color-mix()` or `oklch()` at runtime.
- 19 variants in v1: Paigares (Hell, Dunkel), Catppuccin (Latte, Frappé, Macchiato, Mocha), Gruvbox (Light, Dark), Nord, Rosé Pine (Main, Moon, Dawn), Tokyo Night (Night, Storm), Dracula (Dracula, Alucard) and Kanagawa (Wave, Dragon, Lotus). A variant whose token moved by ΔL > 0.02 is labelled "angepasst"; ΔL > 0.08 needs the owner's consent. Six more families follow in v1.1.
- Ink is stored by id (ADR-0004): seven selectable inks with a light and a dark value, plus teal for imports. Exports use the light set; recognition renders black on white.
- The contrast gate blocks the build: text ≥ 4.5:1; borders, focus, icons, lasso and uncertainty marks ≥ 3:1; every ink on every paper, on white and on every highlighter band ≥ 4.5:1; highlighter against paper ≥ 1.3:1; grid lines ≤ 2.0:1; syntax colours ≥ 4.5:1; default pens ΔE ≥ 8 under colour-vision deficiencies.

## Consequences

- `cargo xtask themes --check` runs in pr-fast.
- A new theme is data, not code.
- Principle P4 (no raw colours or sizes) can be checked in CI.

## Links

- [Plan: Designsystem](../plan.md)
- [Architecture §14](../design/architecture.md)
- [UX design system §8](../design/ux-design-system.md)
- [Research: design](../design/research/design.md)
