# Beauty round: Einstellungen (settings)

- Screen: `settings` (spec `docs/screens/settings.md`)
- Date: 13 December 2026
- Change note: first round for Test 1 (20 December 2026), browser build against the MockBackend demo data (`?mock=demo`)
- Loops: 3 (final loop 3)
- Tier: rare screen, bar 8 (ADR-0036). The only registry action at rest is `nav.back` (frequency L). Navigation every screen carries (`nav.back`, `more.open`) does not decide the tier (skill step 7). The form controls are list rows outside the budget, and ADR-0036 names Einstellungen a rare screen.
- Rubric hash: 7895750d2a4c
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; German and English shots; states ready, pen editor open (Stift 2) and error
- Raters: two `schoenheitsbewerter` agents in fresh contexts (`rater-1.md`, `rater-2.md`); no third rater, the scores did not differ
- Note: the spec's "Beauty round" table is filled in by the orchestrator.

Result: pass (uncalibrated; below the bar of 8 after three loops, open findings become issues)

## Scores of the final loop (loop 3)

The score that counts is the lower of the two raters. Both raters gave the same scores, so it equals each of them.

| Viewport | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? |
| --- | --- | --- | --- | --- | --- |
| 412x915 | 8 | 8 | 7 | 6 | Nein |
| 800x1280 | 8 | 8 | 7 | 6 | Nein |
| 1280x800 | 8 | 8 | 7 | 6 | Nein |
| R1 landscape | 8 | 8 | 7 | 6 | Nein |

Against the bar of 8: Minimalismus and Gesamtwirkung hell reach it; Gesamtwirkung dunkel (7) and Praktikabilität (6) stay below it at every viewport.

Counting note: both raters counted the settings fields as content, as with list rows, not as controls at rest. A literal count gives 9 to 11 focusable elements on the first phone viewport, over the budget of 8, and would turn "Zu viel?" into Ja. The skill does not say how settings screens are counted; both raters ask for a rule.

## Caps and pending audit items (loop 3)

- One cap applies: Robustheit, so Praktikabilität is at most 6. The spec's loading state is not captured by the shots tool. Probed by hand with latency=1500 it is a completely blank page (no header, no back arrow, no skeleton), because `packages/ui/src/main.ts` awaits `prefs.get` before it mounts any screen, so the screen's own skeleton branch is never reached. The fix is in the app shell (app-integration workflow, spec open question 1).
- No other cap. 24 German and 24 English shots: caps empty, overflow 0, no console errors, smallest font 14 px, smallest target 48 px (40 px with the mouse at 1280x800), 4 type sizes on ready shots (at most 3 on pen shots, 2 on error shots), 3 weights.
- axe-core: 0 violations at 412x915 and 1280x800, light and dark, ready and with the pen editor open.
- Behave audit (`node tools/behave-audit/index.mjs`, run again on 13 December 2026): exit 0, 15 checks, all counts 0, no count above the baseline. No hits remain in `packages/ink/src/render/theme.ts` or `packages/ink/src/engine.ts`, so nothing is open there.
- Chromium e2e: 14 of 14 passed. No flow touches Einstellungen; the WebKit tests fail only because WebKit is not installed.
- Ratchet against loop 2: no metric got worse. Controls at rest on the pen shots at 412 and 1280 fell from 1 to 0 because the header scrolls out of view; type sizes on those shots fell from 4 to 3.

## History of all loops

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 8/7/6/7 | 8/8/7/8 | 8/8/7/7 | 8/8/7/8 | 9 | `polish-1.md` |
| 1 | fail | 8/7/6/6 | 8/8/7/6 | 8/8/7/6 | 8/8/7/6 | 5 | `polish-2.md` |
| 2 | fail | 8/8/7/6 | 8/8/7/6 | 8/8/7/6 | 8/7/7/6 | 3 | `polish-3.md` |
| 3 | fail | 8/8/7/6 | 8/8/7/6 | 8/8/7/6 | 8/8/7/6 | 4 | none (last loop) |

Scores read Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität; the R1 column of loops 0 to 2 is rater 1 only.

- Loop 0: no caps; 9 findings.
- Loop 1: two caps. (1) Ratchet, Konsistenz: type sizes per screen went from 4 to 5 (18 px added) on the ready and pen shots at all four sizes, so Gesamtwirkung was at most 8. (2) Behave audit: 1 hit outside the two pending files, `rawPxLength` in `packages/ui/src/screens/Editor.svelte:1088` (not this screen's file), so Praktikabilität was at most 7. Noted, not a cap: controls at rest at 412 pen shots read 1 (`nav.back`) against 0 in loop 0; loop 0's 0 was a measuring artefact of the scrolled header.
- Loop 2: one cap. Robustheit: the loading state renders an empty page (same cause as in loop 3), so Praktikabilität was at most 6. Type sizes went from 5 back to 4; the Editor.svelte hit was gone.
- Loop 3: the same Robustheit cap. The scores did not change against loop 2.

## Open findings (the five changes the final raters still name)

1. Loading state, all viewports: mount the header (back arrow and title) before `prefs.get` resolves and show skeleton sections after 100 ms, never a blank page. Both raters. This lifts the Robustheit cap.
2. Marker swatches in the dark theme, all viewports: Gelb, Grün, Blau, Rosa and Orange read as muddy olive, green and brown; the "Gelb" dot on the Stift 2 row nearly vanishes on the surface. Use dark-theme inks that keep their hue. Both raters.
3. Gesten toggles, 800x1280, R1 and 1280x800 below the fold: the toggle rows are capped at the hint measure, so their right edge sits 48 to 100 px inside the right edge of the Stifte card and the chevrons. Cap only the label text. Both raters.
4. Pen editor, 800x1280, 1280x800 and R1: the editor content is capped at about 320 px inside a 750 to 776 px card, so the right half is empty. Cap the card, or use two columns. Also: Kugelschreiber and Bleistift icons look alike (rater 1), and Stiftart options have no visible edges (rater 2: use one segmented control).
5. Theme previews, all viewports, most on 412x915: preview strip and select are two blocks for one choice; four blocks take about 290 px of the first 915 px, and the bright "Helles Thema" preview glares in dark mode (the black one dominates in light). Put the preview inside the select or shrink it to a swatch. Both raters.

Smaller findings named by the raters (not among the five): on R1 the pen shot scrolls the editor into view so that the title is cut at the top edge; the hint "Paigares lädt neu…" is permanent although read once; "Automatisch" under "Mit dem Finger schreiben" has no hint; uneven vertical rhythm before "Gesten" (36 px against 44 px for other section heads); the way back is visible only by scrolling or Escape while a pen editor is open.

## Issues to open

The orchestrator opens these; none are opened by this run.

### 1. Einstellungen: show header and skeleton while preferences load
Body: With a 1500 ms latency, `?mock=demo#/settings` shows a blank page: no header, no back arrow, no skeleton. `packages/ui/src/main.ts` awaits `prefs.get` before it mounts any screen, so the screen's loading branch (spec behave `page.loading`) is never reached. Mount the shell first, show the header at once and three skeleton sections after 100 ms. Caps Praktikabilität at 6 on all viewports. Other screens that read preferences first are probably affected. Source: `docs/reviews/settings/2026-12-13/`.

### 2. Einstellungen: marker and ink swatches are muddy in the dark theme
Body: In the dark themes the pen swatches in the pen editor and the dot on the Stift rows are dimmed to olive, dark green and brown. "Gelb" reads as brown and nearly disappears on the Stift 2 row. Use dark-theme ink variants that keep their hue and contrast against the surface. Gesamtwirkung dunkel is 7 because of this and the glaring light preview. Source: `docs/reviews/settings/2026-12-13/`.

### 3. Einstellungen: align the Gesten switches with the card edge
Body: The two Gesten rows are capped at the 65ch hint measure, so on 800x1280 and wider the switches end 48 to 100 px inside the right edge of the Stifte card and the selects. Cap only the label text and keep the switch at the right edge. Source: `docs/reviews/settings/2026-12-13/`.

### 4. Einstellungen: pen editor leaves half the card empty on wide screens
Body: The inline pen editor is about 320 px wide inside a 750 to 776 px card. Either narrow the card to the editor or lay Stiftart and Farbe/Breite out in two columns. Also give Kugelschreiber and Bleistift distinguishable icons, and consider one segmented control with visible edges for Stiftart. On R1 the scroll-into-view leaves the title "Einstellungen" cut at the top edge. Source: `docs/reviews/settings/2026-12-13/`.

### 5. Einstellungen: merge the theme preview into its select
Body: Each theme has a 54 px preview strip and a select, four blocks for two choices, about 290 px of the first phone screen for a setting changed once. The black preview in light and the white one in dark are the heaviest element in view. Draw the sample inside the select row or reduce it to a small swatch beside the name. Source: `docs/reviews/settings/2026-12-13/`.

### 6. Beauty skill: say how settings screens are counted
Body: `metrics.json` counts only registry actions at rest. A literal count of focusable fields on Einstellungen at 412x915 gives 9 to 11, over the budget of 8, and two raters could answer "Zu viel?" differently. State in `.claude/skills/schoenheit/SKILL.md` that form fields on a settings screen count as content, like list rows. Source: `docs/reviews/settings/2026-12-13/`.

## Evidence

- Screenshots are not committed. They are in `/tmp/claude-0/s/148651424614/scratchpad/rounds/settings/loop-3/shots` (German; English in `shots-en`), earlier loops in `loop-0` to `loop-2` of the same folder, and can be made again with `tools/beauty-shots`.
- Reports of the final loop: `ux-audit.md`, `walkthrough.md`, `copy-check.md`, `accessibility-review.md`, `ui-review.md`, `anti-slop.md`. Raters: `rater-1.md`, `rater-2.md`. Metrics: `metrics.json`. Polish notes: `polish-1.md`, `polish-2.md`, `polish-3.md`.
