# UX audit: export (round 2, 23 December 2026)
Built UI of the pull request, with the mock. Code: `packages/ui/src/components/ExportSheet.svelte`, `ExportCard.svelte`, `StatusCard.svelte`, `lib/export.svelte.ts`. Shots: `shots-B/export-*`: ready (one page), unchecked, none, png-mixed, progress, running, done, error-write, error-typeset, empty, loading; the first four in 412, 800, 1280 light, the rest 412 and 1280 dark.
Result now: 0 defects, 9 cosmetic open. "Alles exportieren" is the owner's name and not a finding.

## Hard gate
Banned list pass (shadows are tokens, none visible in dark). Slide-over with several choices justified (export.md); native `<dialog>` with Esc. Verb-first buttons ("PDF exportieren", "2 Bilder exportieren"). Metrics: overflow 0, font 14 (12 on menu shortcut hints only), targets 48 / 40, no console errors.

## Round 1, checked
1. **Defect, second export shows the generic failure: fixed.** `start` answers `error_export_running` (export.svelte.ts:80); `shots-B/export-running-412x915-paigares-dark.png` shows "Es läuft schon ein Export. Warte, bis er fertig ist." under the button.
2. Progress starts at "Seite 0 von 3": **still open** (export.svelte.ts:117-121; `export-progress-412x915-paigares-dark.png`).
3. Dead key `export_page_selected`: **fixed** (not in de.json or en.json).
4. Close buttons without tooltip: **still open** (ExportSheet.svelte:305, StatusCard.svelte:56).
5. Cards ignore Esc: **fixed**, Esc inside the card cancels or closes (StatusCard.svelte:33-38, ExportCard.svelte:68, 81).
6. Hint and note say one thing twice: **fixed**, hint is "Reinschrift mit Gliederung." (de.json:287; `export-unchecked-*`).
7. One page: "Alles exportieren" and one thumbnail repeat: **fixed**, the row shows only above one page (ExportSheet.svelte:357; `export-ready-412x915-paigares-light.png`).

## Open cosmetic
1. Progress "Seite 0 von 3" before the first page.
2. Close X without tooltip (ExportSheet.svelte:305, StatusCard.svelte:56).
3. "7 Lesarten sind ungeprüft…" uses jargon (de.json export_unchecked).
4. Typeset error: way line and button say the same (de.json:208, 33).
5. Phone: note plus "Zuerst prüfen" take two rows and the grid is cut after one row (`export-unchecked-412x915-paigares-light.png`).
6. Unselected formats have no frame; list looks loose (`export-ready-412x915-paigares-light.png`).
7. Toast repeats the file name without a way to find the file (de.json:577).
8. Typeset error card: the button is full width and centred, the write error's button is right-aligned (`export-error-typeset-412x915-paigares-dark.png` vs `export-error-write-…`).
9. Count line is a live region that speaks on open (ExportSheet.svelte:376), LIVE to check.

## After this report

Changed after these reports: the thumbnails keep three columns on the phone, "Wähle mindestens eine Seite." stands in the footer above the button and no longer moves the pages by 33 px, and the progress card has Abbrechen beside its text.
