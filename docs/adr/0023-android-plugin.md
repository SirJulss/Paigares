# ADR-0023: Android plugin

**Status:** Proposed (decided after SP-RENDERER, SP-BG-UPLOAD)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

wry does not handle `onRenderProcessGone`, so the whole app dies when Android reclaims the renderer. The S Pen button arrives as the main button. Uploads stall while the app is in the background.

## Decision

`tauri-plugin-paigares-android` (Kotlin):

- the S Pen button as eraser, with all historical points (`addBatch`);
- gesture exclusion as a ±100 dp band at the pen;
- `onRenderProcessGone` through wry's class extension, with a restart on the same page;
- WorkManager for uploads in the background, also with the screen off;
- llama-server from `nativeLibraryDir` (ADR-0012), and `content://` reads for shared and picked files.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-RENDERER (2 days) | The class extension reaches wry; after `chrome://crash` the same page is back within 2 s, in 20 of 20 runs, and no stroke is lost | A pinned fork of wry plus an upstream PR |
| SP-BG-UPLOAD | Screen off 2 s after the photo: the photo reaches R1 in ≤ 5 s p95 over 20 runs | A foreground service of type `dataSync` |

## Consequences

- Budget rows 8 and 20 depend on this plugin.
- Shipping without the crash hook is not an option.

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Eingabe und Darstellung (Android-Plugin); Was die App kann › Tafelfoto](../plan.md)
- [Architecture §10, §16 (S9)](../design/architecture.md)
- [Research: quality](../design/research/quality.md)
- [Review: engineering (M10, M11)](../design/reviews/engineering.md)
- [Spike registry](../spikes.md)
