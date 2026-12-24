# ADR-0053: Tiles ahead of the view, and a coarse picture under them

**Status:** Accepted. Supersedes only the byte caps of the tiles in [ADR-0003](0003-ink-engine.md) (24 MiB on phones, 48 MiB on desktops) and the rule that only the screen is painted; the rest of ADR-0003 and [ADR-0037](0037-ink-live-layer-and-tiles.md) stays in force.

**Date:** 2026-12-24

**Deciders:** SirJulss and the build

## Context

The owner's first test on R1 (24 December 2026): "when I zoom in and move, you see everything outside the view being loaded, and it lags a little". The engine painted only the tiles on the screen, 150 ms after the view had come to rest. While two fingers moved a zoomed page, the measured share of the screen without any tile was 52 % on average and 90 % at worst in WebKitGTK (32 % and 52 % in Chromium). Every report of a finger also moved the page by itself, several times per frame.

## Options

- **Tiles ahead, and a coarse picture under them** (chosen): nothing blank in all five measured movements, for twice the memory.
- **Only tiles ahead:** a drag that is faster than the painting still outruns them.
- **Keep the tiles of the old zoom longer:** covers a zoom in place, but not a move after it.

## Decision

- Tiles are painted while the view moves, one ring around the screen and two in the direction of the movement. What is on the screen comes first, then the ring, then the coarse picture. A tile the view has passed before its turn is dropped.
- Under the tiles lies a coarse picture of the pages around the view, at one scale for every zoom. It shows only where a sharp tile is missing.
- Tiles beside the screen and the coarse picture behind a complete screen are invisible (`visibility: hidden`). Never `display: none`: WebKitGTK (2.52.6 and 2.54.3) shows a canvas empty that it had shown before, once the canvas or an element around it leaves the rendering and comes back, until something is drawn into it. The first version did that, and the page was blank after scrolling down and up (owner's third test on R1, the same day). It costs about 6 % of the frame time in the software renderer of the build machine.
- The tiles may hold 96 MiB, 48 MiB on phones; a quarter of it is the coarse picture.
- The view changes at most once per frame, whatever the fingers report.

## Consequences

- The page stays covered while it moves and zooms, and turns sharp after 200 to 350 ms instead of 340 to 1,170 ms (WebKitGTK on the build machine).
- Up to 48 MiB more memory on desktops, 24 MiB on phones. Budget row 8 (350 MB on a 4 GB phone) is to be measured with it.
- With the software renderer of the build machine a frame takes about 5 to 15 % longer than before. The frame rate on R1 is the owner's to judge.

## Links

- Plan, "Entscheidungen beim Bau", 24.12.2026
- `packages/ink/README.md`, "Tiles and the budget"
- `packages/ink/src/render/tiles-zoom.test.ts`, "moving a zoomed page"
