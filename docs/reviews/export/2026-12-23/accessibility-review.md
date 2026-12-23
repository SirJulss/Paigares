# Accessibility review: export (round 2)
WCAG 2.2 AA (profile). No browser this round: code of `ExportSheet.svelte`, `ExportCard.svelte`, `StatusCard.svelte`, and `shots-B/export-*` with metrics. LIVE marks what needs a run. Result now: 0 critical, 0 major, 3 minor (cosmetic).

## Round 1, checked
1. **Major, false failure alert on a second export: fixed** (export.svelte.ts:80; the sheet's `role="alert"` now speaks the true cause, ExportSheet.svelte:223-230, 440; `export-running-*`).
2. Close buttons without tooltip: **still open** (ExportSheet.svelte:305, StatusCard.svelte:56). The accessible name "Schließen" exists.
3. Cards ignore Esc: **fixed** (StatusCard.svelte:33-45).
4. Count line speaks on open: **still open** (ExportSheet.svelte:376), LIVE.

## Keyboard (code)
| Element | Result | Source |
| --- | --- | --- |
| Dialog | `showModal`, labelled by the title, Esc closes, focus back to the opener | ExportSheet.svelte:111, 291-296 |
| Format radios | native radios, focus starts on the checked one | ExportSheet.svelte:113 |
| Alles exportieren | tri-state checkbox, `indeterminate` | ExportSheet.svelte:104-107 |
| Thumbnails | `role="checkbox"`, `aria-checked`, name "Seite 3"; arrows, Shift, Ctrl+A | ExportSheet.svelte:177, 388-396 |
| Primary | `aria-keyshortcuts`, Ctrl+Enter | ExportSheet.svelte:446 |
| Progress card | `role="group"`, hidden status speaks every 10 pages | StatusCard.svelte:41-66 |
| Failed card | `role="alert"`, Esc closes | StatusCard.svelte:43 |
Meaning is not colour-only: the none-selected message is text (`export-none-*`); checked boxes carry a tick.

## Open
1. **cosmetic** 2.5.3 Close X has no visible tooltip.
2. **cosmetic** 4.1.3 Count line live on open.
3. **cosmetic** 1.4.1 Progress and failure cards differ by text only; a running and a failed card look alike at a glance (`export-progress-*` vs `export-error-write-*`), the alert role covers assistive tech.
## Metrics
overflow 0, targets 48 / 40, font 14. Thumbnails are whole-button targets. Contrast not recomputed.
## LIVE needed
Focus return after Esc on a card; tri-state announcement; Ctrl+A in the grid; 200 percent zoom of the sheet on the phone.

## After this report

Changed after these reports: the thumbnails keep three columns on the phone, "Wähle mindestens eine Seite." stands in the footer above the button and no longer moves the pages by 33 px, and the progress card has Abbrechen beside its text.
