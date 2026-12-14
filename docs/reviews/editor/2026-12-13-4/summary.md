# Beauty round: Editor (editor), confirming round after the toast and menu fixes

- Screen: `editor` (spec `docs/screens/editor.md`)
- Date: 13 December 2026
- Change note: this is the fresh round after the owner's decision on the first round ([decision.md](../2026-12-13/decision.md)), run once more after the owner let the editor go into Test 1 with a written exception ([decision.md](../2026-12-13-2/decision.md)) and decided that Ansicht leaves the bar until Test 3. The short round after that change ([summary.md](../2026-12-13-3/summary.md)) found one defect, the toast over the top of the page on tablet and laptop. It is fixed (plan, "Hinweise unten"), together with two cosmetic points and a separate place for "Vorlesung in den Papierkorb" in ⋮. This round rates the editor once more, with no polish loop. Browser build against the MockBackend demo data (`?mock=demo`), Test 1 on 20 December 2026.
- Loops: 1 (loop 0 only; no polish pass in this round, so there is no `polish-<n>.md` here; the polish notes of the earlier pass are in `../2026-12-13-2/`)
- Tier: frequent screen, bar 9 (ADR-0036 names the Editor as frequent). The tier rests on Stift 1 to 4 (M), Radierer (M) and Rückgängig (M) at rest in `docs/screens/editor.md`. Lasso, Wiederholen, zoom, Einfügen, the selection actions are L or lower; nav.back and more.open do not decide the tier. Ansicht (view.menu) has no place in the bar until Test 3.
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; 11 states (88 shots)
- Raters: two `schoenheitsbewerter` agents in fresh contexts (`rater-1.md`, `rater-2.md`); no third rater, no two scores differ by more than 2
- Note for the raters: the round captures 1280x800 with a mouse, so the smallest target there reads 40; the e2e proves 48 px with touch at that size.
- Screenshots: `/tmp/claude-0/s/148651424614/scratchpad/fresh/editor/loop-0/shots` (English shots in `loop-0/shots-en`); they stay out of the repository.
- Ratchet: compared with [../2026-12-13-3/metrics.json](../2026-12-13-3/metrics.json). No metric changed: same 88 shots, same controls at rest, page share, smallest target, smallest font, overflow, type sizes and weights; no caps, no console errors.

Result: pass (uncalibrated; written exception by the owner on 13 December 2026, see [../2026-12-13-2/decision.md](../2026-12-13-2/decision.md): no cap, no "zu viel", and no new defect; the defect of the round before, the toast over the top of the page, is fixed, and the three remaining non-cosmetic points are the known ones the decision accepts and that become issues)

## Scores of the final loop (loop 0)

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | Nein |
| 800x1280 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | Nein |
| 1280x800 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | Nein |
| R1 landscape | 9/8/8/8 | 9/9/9/8 | 9/8/8/8 | Nein |

Against the bar of 9: Minimalismus is 9 everywhere and Gesamtwirkung is 9 in both themes up to 1280x800. Praktikabilität is 8 on every size, and Gesamtwirkung is 8 on R1 (rater 1). The screen does not reach the bar, so the result is blocked. The owner's written exception of 13 December 2026 covers Test 1 ([decision.md](../2026-12-13-2/decision.md)), and the open points become issues.

## Loop history

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | 9/8/8/8 | none | 3 not cosmetic, 2 cosmetic |

No polish loop was run: this round checks the editor once after the fixes.

## Checks of the final loop

- Shots: 88, none hit a cap; no overflow, no console errors, no text under 12 px (smallest 12). Page share 0.93 (412x915), 0.956 (800x1280), 0.93 (1280x800), 0.948 (R1). Smallest target 48 (40 at 1280x800 only because that capture uses a mouse).
- Chromium e2e through the shared lock: 185 of 185 passed.
- axe: 44 state runs (412x915 and 1280x800, light and dark), 0 serious or critical.
- Contrast gate: not rerun in this round (no token or theme file changed); the last passing run is in `../2026-12-13-3/summary.md`.

## Caps

None. The metrics file has no contrast or step-count fields per shot, so the raters could not check those two caps from the data; the checks above cover them.

## The five most important changes the final raters still name

1. ⋮ menu, row "Seitenbreite" (both raters, all viewports): a zoom-out icon on the left and a zoom-in icon on the right of a "fit width" row read as ambiguous, and the right icon is a second target in a menu row. Make it one action, or an explicit − / % / + segment.
2. Seitenübersicht, tile "Leere Seite" (both raters, all viewports): it does not say that it adds a page. Label it as an action ("Neue Seite" or "Seite hinzufügen") with a plus.
3. Page width on R1 and wide windows (rater 1): at 1920x1080 Seitenbreite stretches the page to about 1,890 px, so ink is poster-sized and about a third of a page is visible. Cap the page width and centre it. The spec sets Seitenbreite as the default, so this needs an owner decision.
4. Selection bar, the page-with-arrow icon (rater 2): it cannot be guessed; use a clearer icon or a short label, and a tooltip on desktop.
5. ⋮ menu (both raters): "Vorlesung in den Papierkorb" has a near-identical icon to the page-trash entry (rater 1); a divider per row adds no grouping and the menu will grow long (rater 2); the "Einstellungen…" ellipsis is the only one although it opens a screen (rater 1). Also named, cosmetic: the gap between tool group and Rückgängig on the wide bars, the 1,300 px stretch between tools and ⋮ at R1, shortcut hints at exactly 12 px.

Kept as good by the raters: the toast now sits above the bar in thumb reach and covers no tool; the error state; the calm bars in both themes.

## Issues to open

Drafts only; no issue has been opened.

1. Title: Editor: the Seitenbreite row in ⋮ reads as two actions
   Body: The row has a zoom-out icon on the left and a zoom-in icon on the right, so a newcomer cannot tell whether it fits the page or zooms out, and the right icon is a second target inside a menu row. At 1280x800 the shortcut Strg+0 sits between label and zoom-in. Make it one action (fit width, icon of the spec), with zoom left to pinch and shortcuts, or an explicit − / % / + segment. All viewports. Praktikabilität 8.
2. Title: Editor: the "Leere Seite" tile in the Seitenübersicht does not say it adds a page
   Body: The dashed tile reads as an existing blank page. Label it as an action ("Neue Seite" or "Seite hinzufügen") with a plus and give it a clear hover and press state. All viewports. Praktikabilität 8.
3. Title: Editor: cap the page width on R1 and wide windows
   Body: At 1920x1080 Seitenbreite stretches the page to about 1,890 px; handwriting looks poster-sized and one screen shows about a third of a page. The tool group also sits about 1,300 px from ⋮. Cap the page width and centre it, or open at a whole-page fit. The spec sets Seitenbreite as the default, so this needs an owner decision. Gesamtwirkung 8 and Praktikabilität 8 on R1.
4. Title: Editor: selection bar "Auf Seite verschieben…" icon cannot be guessed
   Body: The page-with-arrow icon does not say that the selection moves to another page; on touch its name shows only after a long press. Use a clearer icon or a short word where there is room; make sure a tooltip names it on desktop. Praktikabilität 8.
5. Title: Editor: tidy the ⋮ menu (trash icons, dividers, ellipsis)
   Body: "Vorlesung in den Papierkorb" and "Seite in den Papierkorb" have near-identical icons; give the lecture entry a notebook-with-x icon and keep it last. Every row has its own divider, which adds no grouping and makes the menu long as entries are added; keep one divider before the two trash entries and Einstellungen…. Drop the ellipsis on "Einstellungen…" because it opens a screen. Cosmetic.
6. Title: Editor: spacing on the wide bars and shortcut hint size
   Body: On 800x1280, 1280x800 and R1 lasso and Rückgängig are as far apart as two pens, so the bar reads as one row of eight icons; add a slightly larger gap between the tool group and the edit group. The shortcut hints and tooltip are 12 px, exactly at the limit, and add a third type size. Cosmetic.
7. Title: Editor: Seitenübersicht close control and the phone bar gap (carried over)
   Body: On 412x915 the overview's close X is at the top right, out of thumb reach (Esc and tapping a tile also close it), and the reserved Wiederholen slot leaves about 117 px between Rückgängig and ⋮ at rest. Both cosmetic and known from the previous round.
8. Title: Beauty shots: metrics carry action ids only
   Body: `metrics.json` has no labels, frequencies, contrast results or step counts per shot, so the raters judged frequency from labels and could not check the Kontrast and Schritte caps from the data. Add them. Take the 1280x800 and R1 shots with touch so the 48 px targets show there.
