# UX audit: pdf-import (round 2, 23 December 2026)
Built UI of the pull request, with the mock. Code: `packages/ui/src/lib/pdf-import.svelte.ts`, `components/PdfImportCard.svelte`, `DropHint.svelte`, `StatusCard.svelte`, `actions/registry.ts`. Shots: `shots-B/pdf-import-*`: choose, drop-library, drop-course, drop-editor, drop-busy, busy, progress, done, no-text, not-pdf, several, encrypted, too-large, unreadable, save-failed, and-export, menu-course; 412 and 1280, light and dark.
Result now: 0 defects, 5 cosmetic open.

## Hard gate
Banned list pass (outline, plain pill, flat card). No dialog; the chooser is a listbox in the card. Motion off under reduced motion (DropHint.svelte). Metrics: overflow 0, targets 48 / 40, no console errors; font 14, with 12 only on the shortcut hint in the course menu (`pdf-import-menu-course-1280x800-*`). No `unregistered` control any more.

## Round 1, checked
1. **Defect, a second import dropped silently: fixed.** `#busy()` shows the toast "Ein anderer Import läuft noch. / Versuche es gleich noch einmal." for drop, several files and "PDF importieren…" (pdf-import.svelte.ts:193, 202-204, 218, 228, 249; `pdf-import-busy-412x915-paigares-light.png`). The drop hint says the same instead of inviting the drop (DropHint.svelte:15-26; `pdf-import-drop-busy-*`).
2. "Lege eine PDF nach der anderen ab." gives no safe-line: **still open** (de.json:236; `pdf-import-several-*`).
3. No-text toast was a 7-line column: **fixed**, three lines plus actions (`pdf-import-no-text-412x915-paigares-light.png`; de.json:473, toast detail ToastHost.svelte:30).
4. Chooser rows unregistered: **fixed** (`data-place="row"`, PdfImportCard.svelte:231; metrics empty).
5. Chooser scrolled 5 of 7 with no cue: **fixed at 412 light**, all seven rows show (`pdf-import-choose-412x915-paigares-light.png`); a longer list still scrolls (PdfImportCard.svelte:315-322), not seen.
6. Drop pill covers text: **still open** (`pdf-import-drop-library-*`, `-drop-course-*`).
7. Doc says 512 MB: **fixed** (docs/screens/pdf-import.md:76, 240 say 256 MB).
Also fixed: Close on error cards is now an X at the card's head (StatusCard.svelte:47-60).

## Open cosmetic
1. Several-files card names only the instruction (de.json:236).
2. Too-large card: "Die PDF" on three lines (de.json:242-245).
3. Encrypted and not-a-PDF cards do not say nothing was added (de.json:232-233, 238-239).
4. Drop pill sits over list text.
5. Failed card and progress card look alike except for text and the X (`pdf-import-progress-*` vs `pdf-import-unreadable-*`).

## Unproven
Real PDF.js reading; the "+" path was read in code only (Editor.svelte:847, 1279; registry.ts:196-206); its tooltip "PDF hinzufügen…" is visible in `pdf-import-drop-editor-*`.

## After this report

Changed after these reports: the choice of the course is a modal dialog over a dimmed list, the drop frame has a second line in the background colour (its contrast in the light theme was 1.25:1), the cards have Abbrechen beside their text, an error that only another file solves offers "PDF wählen…", and the result names the lecture.
