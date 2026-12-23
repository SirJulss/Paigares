# Accessibility review: pdf-import (round 2)
WCAG 2.2 AA (profile). No browser and no screen reader this round: code (`pdf-import.svelte.ts`, `PdfImportCard.svelte`, `StatusCard.svelte`, `DropHint.svelte`), `shots-B/pdf-import-*` and metrics. LIVE marks what needs a run. Result now: 0 critical, 0 major, 3 minor (cosmetic).

## Round 1, checked
1. **Major, second import ignored without a word: fixed.** Toast with text and detail (pdf-import.svelte.ts:202-204), hint changes to the busy text (DropHint.svelte:15-26) and is `aria-hidden` by design. LIVE: that the toast region speaks.
2. Chooser options unregistered: **fixed** (PdfImportCard.svelte:231 `data-place="row"`, metrics empty).
3. Error card does not take focus, Esc only inside: **partly fixed**. Esc is handled in the card (StatusCard.svelte:33-45, PdfImportCard.svelte:186, 196); focus still stays on the page when a failure appears, so a keyboard user must Tab to the card. **cosmetic**.
4. Drop hint `aria-hidden`: unchanged, intended; the menu and "+" are the alternative (WCAG 2.5.7), except on the library (see below).

## Keyboard (code)
| Element | Result | Source |
| --- | --- | --- |
| Chooser | listbox takes focus, arrows, Home/End, Enter picks, `aria-activedescendant`, Esc cancels | PdfImportCard.svelte:97-115, 215-232 |
| Progress card | `role="group"`, hidden status every 10 pages, Abbrechen, Esc cancels | StatusCard.svelte:41-71 |
| Error card | `role="alert"`, X named "Schließen", buttons | StatusCard.svelte:43-60 |
| Menu row | "PDF importieren…" in course ⋮, Mod+O | registry.ts:343-352 |
| File dialog cancel | focus back to the opener | pdf-import.svelte.ts:244 |

## Open
1. **cosmetic** 2.4.3 Focus not moved to a failure card.
2. **cosmetic** 2.5.7 The library has no menu alternative to the drop (Library.svelte:91-94); touch has none at all there.
3. **cosmetic** 2.5.3 The card's X has no tooltip (StatusCard.svelte:56).
## Metrics
overflow 0, targets 48 / 40, font 14 (12 only on shortcut hints). Error text is not colour-only. Contrast not recomputed.
## LIVE needed
Screen reader on the busy toast and the progress line; focus order in the chooser at 200 percent zoom; what the real drag shows in a browser (hover events).

## After this report

Changed after these reports: the choice of the course is a modal dialog over a dimmed list, the drop frame has a second line in the background colour (its contrast in the light theme was 1.25:1), the cards have Abbrechen beside their text, an error that only another file solves offers "PDF wählen…", and the result names the lecture.
