# UX audit: editor (canvas exception E2), round of 23 December 2026, second loop
Judged from `l2/shots-A` (120 editor shots, metrics) and the code; no browser run.
Profile: `.ux-profile.md` (draft). Metrics over all 120 editor shots: overflow 0, console errors 0, no unregistered controls, smallest target 48 on touch sizes and 40 at 1280, smallest font 12, at most 4 type sizes per shot, weights 400/500/600.

## Hard gate
1 Banned list: pass. No `backdrop-filter`, gradient, caps, `title=`, native dialog in Editor.svelte, PenEditor, EraserEditor, Floating. Selection halo is a 2 px outline at 0.45 alpha (packages/ink/src/render/overlay.ts:10-13, 125), not a blur.
2 Modal vs inline: pass. Pen, eraser, "+" are popovers; Seitenübersicht is a slide-over (editor-pages-800x1280-paigares-light).
3 Destructive: pass by E1. Page trash gives a toast with Rückgängig (editor-toast-412x915-paigares-light).
4 Copy: pass with notes (copy-check). 5 Motion: pass. 6 Pattern: canvas exception named. 7 Overflow and targets: pass per metrics. 8 Visual finish: pass in light and dark.

## First-loop findings, rechecked
| # | First loop | Now |
| --- | --- | --- |
| 1 | Zoom hidden, closes per step, no readout | **fixed**: one row "- 157 % + Seitenbreite", menu stays open (Editor.svelte:859-875, Menu.svelte:29,110; shots editor-more-412x915-paigares-light, editor-more-1280x800-paigares-dark) |
| 2 | Page position aria-hidden | **fixed**: live region says the page after a scroll rests, and the zoom (Editor.svelte:1690-1695); the visual chip stays aria-hidden on purpose |
| 3 | Undo never disabled | **open**, cosmetic (below) |
| 4 | "+" holds one row | **fixed**: with one entry "+" runs the PDF import directly (Editor.svelte:847-856, 1645) |
| 5 | Width has no sample | **open**, cosmetic |
| 6 | Course name cut | **fixed**: wraps to two lines (editor-slide-1280x800-paigares-light) |
| 7 | Failed lecture, bare bar | **partly fixed**: now heading, safe-note and "Erneut versuchen" (editor-error-412x915-paigares-light); still no lecture name |
| 8 | Halo reads as glow | **closed**: it is the specified outline (overlay.ts) |

## Open findings
1. **defect** The canvas has no keyboard way to move between pages or scroll: no `tabindex` and no arrow, PageUp or PageDown handling in Editor.svelte (only Esc at :1443) or packages/ink/src. Zoom has keys (Mod+-, Mod+=, Mod+0), scrolling has none. Code-only: a browser may still focus the scroller; needs a live check.
2. **cosmetic** Undo is lit on a blank page (editor-blank-1280x800-paigares-dark); `extras` carries `canRedo` but no `canUndo` (Editor.svelte:226).
3. **cosmetic** No stroke sample beside the width slider (PenEditor.svelte:140-160; editor-pen-1280x800-paigares-light, editor-slide-pen-412x915-paigares-dark).
4. **cosmetic** The failed-lecture screen does not say which lecture; the bar shows only "‹" (editor-error-412x915-paigares-light).
5. **cosmetic** The pen popover opens only from the active tool; the caret shows only then (Editor.svelte:1601). A first tap on an inactive Textmarker only switches.
6. **cosmetic** "Seite in den Papierkorb" and "Vorlesung in den Papierkorb" are adjacent rows differing by one word (editor-more-412x915-paigares-light). Both are undoable (E1), so only a risk of a mis-tap.

## Domain skills
page-patterns, surfaces, icon-buttons, motion, colour, typography: pass. keyboard: popovers return focus; the sheet is modal (stage `inert`, Editor.svelte:1686) and Esc closes it (:1452). labels, forms, loaders: n/a.

## Unproven
Contrast of all 19 themes (CI gate), pen-down behaviour, touch long-press tooltips, finding 1 in a live browser.

Open now: 1 defect, 5 cosmetic here; with the copy and review reports 9 cosmetic in total.

## After this report

Changed after these reports: page and arrow keys move through the lecture, so the defect on keyboard scrolling is fixed; "PDF hinzufügen…" has its own icon, the selection bar keeps its distance from the handles, and an ink dot over a slide has a rim of paper.
