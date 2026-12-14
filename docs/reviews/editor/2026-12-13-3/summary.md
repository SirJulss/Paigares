# Beauty round: Editor (editor), confirming round after the Ansicht change

- Screen: `editor` (spec `docs/screens/editor.md`)
- Date: 13 December 2026
- Change note: this is the fresh round after the owner's decision on the first round ([decision.md](../2026-12-13/decision.md)), run once more after the owner let the editor go into Test 1 with a written exception ([decision.md](../2026-12-13-2/decision.md)) and decided that Ansicht leaves the bar until Test 3 (plan, "Ansicht bis Test 3"). One rating pass, no polish loop. Browser build against the MockBackend demo data (`?mock=demo`), Test 1 on 20 December 2026.
- Loops: 1 (loop 0 only; no polish pass in this round, so there is no `polish-<n>.md` here; the polish notes of the earlier pass are in `../2026-12-13-2/`)
- Tier: frequent screen, bar 9 (ADR-0036 names the Editor as frequent). The tier rests on Stift 1 to 4 (M), Radierer (M) and Rückgängig (M) at rest in `docs/screens/editor.md`. Lasso, Wiederholen, zoom, Einfügen, the selection actions and ⋮ are L; nav.back and more.open do not decide the tier. Ansicht (view.menu) is no longer at rest: it stays in the registry with no place until Test 3.
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; 11 states (88 shots)
- Raters: two `schoenheitsbewerter` agents in fresh contexts (`rater-1.md`, `rater-2.md`); no third rater, no two scores differ by more than 2
- Note for the raters: the round captures 1280x800 with a mouse, so the smallest target there reads 40; the e2e proves 48 px with touch at that size.
- Screenshots: `/tmp/claude-0/s/148651424614/scratchpad/fresh/editor/loop-0/shots` (English shots in `loop-0/shots-en`); they stay out of the repository.
- Ratchet: compared with [../2026-12-13-2/metrics.json](../2026-12-13-2/metrics.json). No metric got worse. The only differences are on purpose: `view.menu` is gone from the counted controls at 800x1280, 1280x800 and R1 (controls at rest 10 to 9, 11 to 10 with Wiederholen), and the 8 editor-view shots no longer exist (88 shots against 96), because that state is gone.

Result: blocked

## Scores of the final loop (loop 0)

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/9/9/9 | 9/9/9/8 | 9/9/9/8 | Nein |
| 800x1280 | 9/9/9/9 | 9/9/9/8 | 9/9/9/8 | Nein |
| 1280x800 | 9/9/9/9 | 9/9/9/8 | 9/9/9/8 | Nein |
| R1 landscape | 9/9/9/8 | 9/8/8/8 | 9/8/8/8 | Nein |

Against the bar of 9: Minimalismus is 9 everywhere, and Gesamtwirkung reaches 9 in both themes on the three sizes up to 1280x800. Praktikabilität is 8 on every size (rater 2 on all four, rater 1 on R1) and Gesamtwirkung is 8 on R1 (rater 2). The screen does not reach the bar, so the result is blocked; the owner's written exception of 13 December 2026 covers Test 1 ([decision.md](../2026-12-13-2/decision.md)), and the open points become issues.

## Loop history

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 (rater 1); 9/8/8/8 (rater 2) | none | 3 not cosmetic, 2 cosmetic |

No polish loop was run: this round checks the editor once after the Ansicht change.

## Checks of the final loop

- Shots: 88, none hit a cap; no overflow, no console errors, no text under 12 px. Page share 0.93 (412x915), 0.956 (800x1280), 0.93 (1280x800), 0.948 (R1). Smallest target 48 (40 at 1280x800 only because that capture uses a mouse).
- Core flows: Chromium e2e through the shared lock, 178 of 178 passed, including `flows.spec.ts` with pen events, with touch alone and with the keyboard alone.
- axe: 44 state runs (412x915 and 1280x800, light and dark), 0 serious or critical.
- Behave audit: no count rose above the baseline.
- Contrast gate (`cargo xtask themes --check`): passes.

## Caps

None. The metrics file has no contrast or step-count fields per shot, so the raters could not check those two caps from the data; the checks above cover them.

## The five most important changes the final raters still name

1. Opening zoom at R1 and on windows wider than about 1400 px (both raters): the page fills about 1,900 px at Seitenbreite, handwriting looks about 2.5 times tablet size and only the top third of an A4 page fits. Cap the written page width or open at a whole-page fit. This needs an owner decision, because the spec sets Seitenbreite as the default.
2. The zoom row "Seitenbreite" in ⋮ (both raters, all viewports): a label between a zoom-out icon in the icon column and the other rows reads as ambiguous, and its label sits 3 to 5 px off the other rows. Use a plain leading icon and one − / + pair, or show the zoom level.
3. "Vorlesung in den Papierkorb" beside "Seite in den Papierkorb" in ⋮ (rater 1): near-identical icons, one mis-tap trashes the lecture view. Move the lecture entry behind its own separator or to the lecture row in Kurs and Bibliothek.
4. Selection toolbar "Auf Seite verschieben…" (rater 2): the file-input icon cannot be guessed and its name shows only after a 500 ms long press. Use an icon that reads as moving to another page, or a short word where there is room.
5. Seitenübersicht on the phone (rater 1): the close X sits at the top right, out of thumb reach; a bottom sheet or a bottom close control would fix it. Also named: the toast at the top centre over the ink on the wide sizes (rater 2), the Wiederholen slot gap in the phone bar (rater 2), the pen popover padding at 1280x800 and R1 and the heavy selection halo in dark (rater 1).

## Issues to open

Drafts only; no issue has been opened.

1. Title: Editor: open wide windows at a capped page width instead of Seitenbreite
   Body: At R1 the page fills about 1,900 px at Seitenbreite. Handwriting renders about 2.5 times tablet size and one screen shows about a third of an A4 page, so a student cannot see the previous lines. Both raters name it (Praktikabilität 8, Gesamtwirkung 8 on R1 for rater 2); the tool group also sits about 1,300 px from ⋮. Options: cap the rendered page width, or open at a whole-page fit and keep Seitenbreite in ⋮. The spec sets Seitenbreite as the default, so this needs an owner decision.
2. Title: Editor: the Seitenbreite row in ⋮ is ambiguous and misaligned
   Body: The row has a zoom-out button in the leading icon column and its label starts 3 to 5 px right of the other labels. A newcomer taps the icon expecting the row's action and zooms out. Put Verkleinern and Vergrößern as one − / + pair at the trailing edge, give the row a plain leading icon (move-horizontal, the spec's icon for Seitenbreite) and align the label. Zoom has no shortcut hint while G and Strg+, show one (rater 1, note). All viewports.
3. Title: Editor: "Vorlesung in den Papierkorb" sits next to "Seite in den Papierkorb" in ⋮
   Body: The two entries have near-identical icons and are neighbours, so one mis-tap moves the whole lecture to the trash. Trash is not destructive (undo toast), but it disturbs the writing. Move the lecture entry behind its own separator at the end of the menu, or to the lecture row in Kurs and Bibliothek.
4. Title: Editor: selection toolbar "Auf Seite verschieben…" icon cannot be guessed
   Body: The file-input icon does not say that the selection moves to another page, and on touch its name shows only after a 500 ms long press. Use an icon a newcomer reads as moving to another page, or show the word "Verschieben" next to it on 800x1280, 1280x800 and R1; keep the icon alone on the phone. Praktikabilität 8.
5. Title: Editor: Seitenübersicht close control is out of thumb reach on the phone
   Body: On 412x915 the overview opens full screen with its close X at the top right. It is a W action, so no cap applies, but one-handed use is awkward. Present it as a bottom sheet or move the close control to the bottom.
6. Title: Editor: toast sits at the top centre over the ink on wide sizes
   Body: On 800x1280, 1280x800 and R1 the toast "Seite 1 liegt im Papierkorb" sits just under the tools, where the pen travels most; on the phone it is at the bottom. In dark the inverse toast is the brightest patch on screen (rater 1). It is short and waits for pen-up, so cosmetic. `docs/design/ux-design-system.md` says "m/e: top centre", so moving it needs a plan line or an owner decision.
7. Title: Editor: phone bar gap for the reserved Wiederholen slot
   Body: At rest the reserved Wiederholen slot leaves a gap of 117 px between Rückgängig and ⋮, against about 58 px between the other icons on 412x915. Keep the slot (no layout shift) but space the controls evenly at rest. Cosmetic.
8. Title: Editor: pen popover padding at 1280x800 and R1, and the selection halo in dark
   Body: The "Kugelschreiber" segment runs to within a few px of the popover frame while the other segments have more padding. In dark, the halo on selected strokes is heavy. Both cosmetic.
9. Title: Beauty shots: metrics carry action ids only
   Body: `metrics.json` has no labels, frequencies, contrast results or step counts per shot, so the raters took frequencies from the registry and could not check the Kontrast and Schritte caps from the data. Add them. The 1280x800 and R1 shots should also be taken with touch so the 48 px targets are visible there.
