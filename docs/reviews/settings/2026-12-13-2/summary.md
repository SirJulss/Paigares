# Beauty round: Einstellungen (settings), fresh round

- Screen: `settings` (spec `docs/screens/settings.md`)
- Date: 13 December 2026
- Change note: fresh round after the owner's decision to rerun the rounds that blocked (the first round of this screen is in [../2026-12-13/](../2026-12-13/summary.md); that folder has no `decision.md`). Browser build against the MockBackend demo data (`?mock=demo`), for Test 1 (20 December 2026).
- Loops: 2 (loop 0 and loop 1; final loop 1)
- Tier: rare screen, bar 8 (ADR-0036). The spec lists one registry action at rest, `nav.back` (frequency L). Navigation every screen carries (`nav.back`, `more.open`) does not decide the tier (skill step 7), and ADR-0036 names Einstellungen a rare screen. The form controls are list rows outside the budget.
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; states ready, pen editor open (Stift 2), loading and error
- Raters: two `schoenheitsbewerter` agents in fresh contexts (`rater-1.md`, `rater-2.md`); no third rater
- Screenshots: `/tmp/claude-0/s/148651424614/scratchpad/fresh/settings/loop-1/shots` (32 shots, not in the repository)

Result: pass (uncalibrated; rare screen: every counted score reaches the bar of 8, and the eight open report findings become issues)

## Scores of the final loop (loop 1)

The score that counts is the lower of the two raters. Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. "Zu viel?" is Nein in all cases.

| Viewport | Rater 1 | Rater 2 | Counts |
| --- | --- | --- | --- |
| 412x915 | 8/8/8/8 | 9/8/8/9 | 8/8/8/8 |
| 800x1280 | 8/8/8/9 | 9/8/8/9 | 8/8/8/9 |
| 1280x800 | 8/8/8/8 | 9/8/8/8 | 8/8/8/8 |
| R1 landscape | 8/8/8/9 | 9/8/8/9 | 8/8/8/9 |

Every counted score is 8 or more, so the counted scores reach the tier's bar of 8. The loop counted as not passed only because more than three report findings stayed open (two of them not cosmetic: the 40 px targets measured with a mouse at 1280x800, which the plan allows for a pure mouse and the R1 checklist confirms on the device, and outdated German text in the shots, which came from messages compiled before an edit and is fixed in the build). Both raters counted only `nav.back` as a control at rest and treated the settings fields as page content.

## Caps (final loop)

- None. 32 shots: caps empty, overflow 0, no console errors, smallest font 14 px, smallest target 48 px (40 px with the mouse at 1280x800), 4 type sizes on ready shots, 3 weights.
- Consistency (Gesamtwirkung at most 8) was applied by rater 1 for the loading skeleton that does not match the loaded layout. This is a rater's reading, not a skill cap.

## History of all loops

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 (rater 1) | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 8/8/8/7 | 8/8/8/7 | 8/8/8/7 | 8/8/8/7 | 1 not cosmetic, 5 cosmetic | `polish-1.md` |
| 1 | pass for a rare screen, findings open | 8/8/8/8 | 8/8/8/9 | 8/8/8/8 | 8/8/8/9 | 2 not cosmetic, 6 cosmetic | none (final) |

- Loop 0: one cap. axe (serious): in the loading state, `div.loading[aria-busy=true]` carried an aria-label but no role (aria-prohibited-attr, `Settings.svelte` line 319), at 412x915 and 1280x800, light and dark. Praktikabilität was at most 7. Everything else was clean: 32 shots, overflow 0, no console errors; behave audit 15 checks all 0; ratchet against the first round showed no metric worse (the loading state is now captured); Chromium e2e 85 of 85 passed on commit a6b097a; no flow with pen events or touch only touches this screen, so no Schritte cap. Full-page captures of the sections below the first viewport are in `/tmp/claude-0/s/148651424614/scratchpad/fresh/settings/loop-0/extra/`.
- Loop 1: no caps. The loading-state cap is gone.

## The five most important changes the final raters still name

1. Loading skeleton, all viewports: build it in the shape of the loaded layout (narrow segment, full-width select, narrow segment, hint, 4 pen rows) and drop the pair of half-width bars. Both raters.
2. Segmented controls at 412x915: stretch Darstellung and Sprache to the full column width so they share the right edge with the select and the Stifte card. Both raters.
3. 1280x800: raise segments, select and accordion targets from 40 to 48 px, as on R1, because this size is also the convertible used with pen and finger. Both raters.
4. Header with `nav.back`: keep it sticky so the way back stays reachable after scrolling into the pen editor (412x915, 800x1280, 1280x800). Both raters.
5. Stifte card: drop one decorative layer, the frame inside a frame when a pen is expanded (rater 1); remove the permanent Sprache reload hint and show it only on change (rater 1). Rater 2 adds: cap the column at about 776 px on 800x1280.

## Issues to open

The orchestrator opens these; none are opened by this run.

### 1. Einstellungen: make the loading skeleton match the loaded layout
Body: The skeleton is a full-width bar plus two half-width bars (and a tall block on the phone). The loaded screen has a hugging segmented control, a full-width theme select, a second segmented control, a hint and four pen rows, so the content jumps when it arrives. Rebuild the skeleton from the ready layout and drop the two-column row. Seen by both raters at all viewports. Source: `docs/reviews/settings/2026-12-13-2/`.

### 2. Einstellungen: segmented controls do not share the right edge with the select on the phone
Body: At 412x915 the Darstellung and Sprache segments end at about 247 and 280 px while the theme select and the Stifte card run to 396 px. Stretch the segments to the full column width (also Schreibhand and Mit dem Finger schreiben). At 800x1280 and R1 the same ragged edge exists next to the 752 and 776 px select. Source: `docs/reviews/settings/2026-12-13-2/`.

### 3. Einstellungen: raise targets to 48 px at 1280x800
Body: With the mouse, segments, select and accordion rows are 40 px high at 1280x800, against 48 px on R1 with the same layout. 1280x800 is also the size of a convertible used with pen or finger. Keep 48 px when the device is touch capable or give the fine-pointer rule a narrower reach. Source: `docs/reviews/settings/2026-12-13-2/`.

### 4. Einstellungen: keep the back button reachable while a pen editor is open
Body: The header with `nav.back` scrolls out of view when the pen editor opens (controlsAtRest 0 on the pen shots at 412x915 and 1280x800). Android back covers the phone; the desktop has no system back gesture. Make the header sticky, or scroll less. Source: `docs/reviews/settings/2026-12-13-2/`.

### 5. Einstellungen: one frame too many around the pen editor
Body: The Stifte card has a surface fill, an outer border and dividers. An expanded pen adds a bordered Stiftart segmented control inside it: a frame inside a frame. Drop the card fill and border or the border of the inner segment. Source: `docs/reviews/settings/2026-12-13-2/`.

### 6. Einstellungen: show the Sprache reload hint only when the language changes
Body: "Paigares lädt neu, sobald du die Sprache wechselst." stays visible all the time although it matters only at the moment of switching. Show it on change, or as a short message after the switch. The hints under Schreibhand and Mit dem Finger schreiben explain behaviour a newcomer cannot guess and stay. Source: `docs/reviews/settings/2026-12-13-2/`.

### 7. Einstellungen: cap the content column at about 776 px at 800x1280
Body: At 800x1280 the column is 752 px wide and the Gesten toggles sit about 700 px from the start of their labels. R1 and 1280x800 use a centred 776 px column. Cap it at the same width or narrower so the toggles sit closer to their labels (rater 2). Source: `docs/reviews/settings/2026-12-13-2/`.

### 8. Einstellungen: wrapped Gesten labels on the phone
Body: At 412x915 the long Gesten labels wrap to two lines next to the toggle. Still readable (both raters); shorten the label text if it is cheap. Source: `docs/reviews/settings/2026-12-13-2/`.

## Files

`rater-1.md`, `rater-2.md`, the six reports of the final loop (`ux-audit.md`, `walkthrough.md`, `copy-check.md`, `accessibility-review.md`, `ui-review.md`, `anti-slop.md`), `metrics.json` (copy of the final loop) and `polish-1.md` (after loop 0).
