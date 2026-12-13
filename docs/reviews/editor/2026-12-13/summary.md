# Beauty round: Editor (editor)

- Screen: `editor` (spec `docs/screens/editor.md`)
- Date: 13 December 2026
- Change note: first round for Test 1 (20 December 2026), browser build against the MockBackend demo data (`?mock=demo`)
- Loops: 3 (final loop 3)
- Tier: frequent screen, bar 9 (ADR-0036 names the Editor as frequent). The tier rests on the actions at rest in `docs/screens/editor.md`: pen.1 to pen.4 (M), tool.eraser (M), edit.undo (M), tool.lasso (L), view.menu (L) and edit.redo (L, after an Undo). The pen, eraser and selection popovers and the zoom, paste and sel.* actions are L or W/R. nav.back and more.open do not decide the tier.
- Rubric hash: 7895750d2a4c
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; 12 states (ready, blank, redo, pen, eraser, selection, view, more, pages, toast, endless, error)
- Raters: two `schoenheitsbewerter` agents in fresh contexts (`rater-1.md`, `rater-2.md`); no third rater, no two scores differ by more than 2
- Note: the spec's "Beauty round" table is filled in by this run.

Result: blocked

## Scores of the final loop (loop 3)

The score that counts is the lower of the two raters. Minimalismus, hell, dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/8/8/8 | 9/9/8/8 | 9/8/8/8 | Nein |
| 800x1280 | 9/8/8/8 | 9/9/8/8 | 9/8/8/8 | Nein |
| 1280x800 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |
| R1 landscape | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |

Against the bar of 9: Minimalismus reaches it everywhere. Gesamtwirkung hell, Gesamtwirkung dunkel and Praktikabilität stay at 8 on every viewport. The screen stays below its bar after three loops and is blocked until the owner decides (`decision.md`).

## Caps and pending audit items (loop 3)

- No cap applies. All 192 shots report empty caps; overflow 0, no console errors, no font under 12 px, no unregistered controls; page share 0.93 to 0.956; smallest target 48 (40 with a mouse at 1280x800); 6 to 7 controls at rest on the phone (budget 8), 10 to 11 on the other viewports (budget 12).
- Pending audit items: `metrics.json` carries action ids only, not labels, frequencies or step counts, so the Schritte cap could not be checked (both raters name this as an evidence gap). The states loading and offline were not captured. The three core flows (pen events, keyboard alone, touch alone) passed in Chromium in loop 1 and were not rerun by the raters.
- Behave audit (`node tools/behave-audit/index.mjs`, run again on 13 December 2026): exit 0, all counts 0, no count above the baseline. No hits remain in `packages/ink/src/render/theme.ts` or `packages/ink/src/engine.ts`, so nothing is open there.

## History of all loops

| Loop | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | 8/8/7/7 | 8/8/7/7 | 8/7/7/7 | 8/7/7/7 | Two axe caps (Praktikabilität at most 7): label-content-name-mismatch on the expanded back button at 1280x800; color-contrast 3.79:1 of the shortcut hints in the menus | 13 | `polish-1.md` |
| 1 | 8/8/7/7 | 8/8/7/7 | 8/7/7/7 | 8/7/7/7 | One cap: behave audit hit of rawPxLength in `Editor.svelte` (a raw 2px in the ink-dot ring), Praktikabilität at most 7 | 7 | `polish-2.md` |
| 2 | 9/8/7/6 | 8/8/7/6 | 8/7/7/6 | 8/7/7/6 | none | 5 | `polish-3.md` |
| 3 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | none | 14 | none (blocked) |

Order of the numbers: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität. Loops 0 to 2 were all fail.

## The five most important changes the final raters still name

1. Pen popover (all viewports, both raters): remove the hint "Der Füller reagiert auf Druck." and fit the 7 colours into one row, so the grey swatch no longer wraps alone.
2. Ansicht (view.menu) icon (800x1280, 1280x800, R1, both raters): the eye icon reads as show/hide or Reinschrift, not as zoom and page overview. Needs a registry icon change (`actions/registry.ts`, `actions/icons.ts`), outside this round's paths.
3. Page placement (1280x800, R1, 800x1280, both raters): the page is flush left with a 30 px grey strip on the right. The fix is in the ink engine (`fitWidth()` leaves the view's x at 0), outside this round's paths.
4. Error state (all viewports, both raters): add a visible heading and an "Erneut versuchen" action next to Zurück.
5. Selection (both raters): show the active Lasso in the bottom bar on 412x915 (or a close action in the selection bar), and give the third selection-bar icon (file with arrow) a clearer icon or a tooltip label.

## Where the screenshots are

`/tmp/claude-0/s/148651424614/scratchpad/rounds/editor/loop-<n>/shots` (n = 0 to 3; English shots in `shots-en`). They are not committed; they can be made again with `tools/beauty-shots`.

## Issues to open

Drafts only; no issue has been opened.

1. Title: Editor: pen popover shows a first-day hint and wraps the seventh colour alone
   Body: Both final raters (loop 3) name it at all viewports. Remove "Der Füller reagiert auf Druck." and lay the 7 colours in one row (smaller gaps or a 7-column grid). Screen: `docs/screens/editor.md`, round `docs/reviews/editor/2026-12-13/`.
2. Title: Editor: Ansicht button uses an eye icon that does not match its menu
   Body: The menu holds Seitenübersicht, Verkleinern, Seitenbreite and Vergrößern; the eye suggests show/hide or Reinschrift. Suggested registry change: `view.menu` gets `scan-search` (and, for the related findings, `tool.lasso` gets `lasso-select`, `lecture.trash` gets `book-x` or `folder-x`). Each new icon goes into `actions/icons.ts` and the sprite, and the spec's registry table changes with it.
3. Title: Editor: page is flush left with an uneven grey strip on the right
   Body: At 1280x800 the page starts at x=2 and leaves about 30 px on the right (R1: 32 px; 800x1280: 14 px left, 18 px right). `fitWidth()` in `packages/ink/src/engine.ts` uses `FIT_MARGIN_PX` for zoom but leaves the view's x at 0. Centre the page or give equal gutters that line up with the bar padding. A CSS padding on the host would not fix it.
4. Title: Editor: error state has no visible heading and no retry
   Body: The state shows one sentence and Zurück. Add a visible heading and an "Erneut versuchen" action next to Zurück, on all viewports.
5. Title: Editor: Lasso mode is not visible on the phone and the selection bar has an unlabelled icon
   Body: On 412x915 Lasso lives only in the menu, so no tool in the bar looks active during a selection. Show the active tool or a close action. The third selection-bar icon (file with arrow) needs a clearer icon or a tooltip label.
6. Title: Editor: page labels disagree ("Seite 1 von 1" next to a second page called "Leere Seite")
   Body: The page indicator does not count the trailing blank page while the overview and toast name it "Leere Seite". Use one name and one count.
7. Title: Editor: marker colour in dark theme reads as a muddy olive block
   Body: Both raters note the yellow marker dot and swatch lose their meaning in dark (rater 1: reads as a smudge; rater 2: the dot almost vanishes in the bar). Check the dark marker token.
8. Title: Editor: back button names the course on desktop and nothing on the tablet
   Body: The bar is inconsistent across sizes and the label names the course, not the lecture. Decide one rule for title or label across 800x1280, 1280x800 and R1.
9. Title: Editor: toast and "Leere Seite" badge sit on top of the page where writing starts (1280x800)
   Body: Move the toast near the bottom edge, as on the phone, and keep it off the page's top centre.
10. Title: Editor: evidence gaps in the shots tool (metrics lack labels, frequencies, step counts; loading and offline not captured)
    Body: `metrics.json` has action ids only, so the Schritte cap cannot be checked and raters infer frequencies from the spec. Add the fields and capture the loading and offline states in `tools/beauty-shots`.
11. Title: Editor: 40 px bar targets at 1280x800 are borderline for pen or finger on a convertible
    Body: `.ux-profile.md` allows 40 px when the only pointer is a mouse. Rater 2 flags it for convertibles. Decide whether the coarse-pointer rule should also apply at this width.
