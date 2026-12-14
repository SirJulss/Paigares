# Einstellungen, polish 1 (after loop 0 of the fresh round, 13 December 2026)

Files changed: `packages/ui/src/screens/Settings.svelte`, `packages/ui/src/components/PenEditor.svelte` (only its `wide` layout, used only by Einstellungen), `packages/i18n/messages/de.json` (one key), `docs/screens/settings.md`, `e2e/tests/settings.spec.ts`, `e2e/tests/screens.spec.ts`.

## Not cosmetic (fixed first, each with a failing test first)

1. **axe serious: aria-prohibited-attr on the loading state** (accessibility-review; both raters; the Praktikabilität cap). `div.loading[aria-busy][aria-label]` is now a `<section>`. A named section is a region, so the name is allowed. Library and Papierkorb already use the same pattern. Test: `settings.spec.ts` "the loading state has no serious axe finding" (axe, wcag2a/aa/21/22 tags, during `latency=1500`). It failed on the base with the aria-prohibited-attr violation and passes now.
2. **Linux-Stifthelfer shown in the browser** (both raters). The row now needs the Tauri shell (`inTauri()` from `lib/connect.ts`) as well as a Linux, non-Android user agent. Test: "Einstellungen in a Linux browser › the Linux pen helper stays hidden" (forces a Linux desktop user agent). It failed on the base and passes now. Spec updated: "shown only in the desktop app on Linux".
3. **Theme pickers: only the one the chosen Darstellung uses** (rater 1). Hell shows Helles Thema, Dunkel shows Dunkles Thema, System shows both. Test: "only the theme the chosen appearance uses is offered". It failed on the base and passes now. Acceptance criterion 2 still holds, because under System and Dunkel the dark picker is there. Spec anatomy updated.
4. **Theme swatch looked like a separate button** (both raters). The swatch is now the select's leading icon: a 32 × 24 chip of the theme's paper with three ink dots, absolutely placed inside the field, `pointer-events: none`. The select's start padding makes room for it. Because it is this small, Paigares Hell no longer glares in dark mode (rater 2's "tone down"). Test: "the theme swatch sits inside its field". It failed on the base and passes now.

## Raters' changes and cosmetic findings

5. **Pen row chevron** (rater 2). It now points down at rest and up when the row is open, so it reads as a disclosure. Spec updated.
6. **Gap under Gesten vs. Stifte** (ui-review; both raters). Before, the Stifte card sat directly under its heading (0 px box gap: `.pens` margin 0 overrode the section rhythm), and the first Gesten label sat 16 px margin plus half a row below. Now both are 8 px, box to box. Test (`screens.spec.ts`, 800 × 1280): "Gesten sits as close to its first switch as Stifte to its card". The difference is 0 px now (measured 8 / 8).
7. **Empty band under Stiftart in the open pen editor** (ui-review; rater 1). From a 660 px editor width (800 × 1280, 1280 × 800, R1), the four pen types stand in one row across the top, and Farbe and Breite share the row below, so both columns end together. Between 560 and 660 px the earlier two-column layout stays. On phones the editor is one column, as before. I first tried stretching the 2 × 2 segments to fill the band, but that made 72 px tall segments, so I dropped it. The existing test "an open pen uses two columns" is replaced by "an open pen puts Stiftart across the top and Farbe beside Breite" (bottoms within 4 px). Spec and the PenEditor header comment updated.
8. **Loading skeleton shaped like the sections** (rater 2). Darstellung: a bar, a segmented control, and two field blocks (auto-fit like the theme fields). Sprache: a bar, a control, and a hint line. Schreiben: a bar, a short label bar, and a card four pen rows tall. It is still a CSS delay of 100 ms with no timer. Spec behaves row updated.
9. **copy-check: German "Radierende und Seitentaste radieren" stutters** (radier ×2). The label is now "Stift umdrehen oder Seitentaste drücken radiert", which follows the pattern of the other gesture label ("Mit zwei Fingern tippen macht rückgängig, …"). English is unchanged ("Eraser end and barrel button erase"). `i18n:check` is clean (glossary included). Spec copy table updated.

## Skipped, with the reason

- **Sprache hint only after a different language is picked** (rater 2). Choosing a language reloads the app at once (`app.svelte.ts`, "a different language needs a reload"), so a hint shown after the pick would never be read. The hint has to warn before the pick. The spec keeps it.
- **English "Pens / Pen 3 / Fountain pen, blue"** (copy-check, cosmetic). "Pen 3" is the registry label `action_pen` shared with the editor's pen bar, and "Fountain pen" is the glossary tool name. Changing either reaches beyond this screen and the glossary. Left as it is.
- **status.error (save error) has no shot** (ux-audit, cosmetic). The states live in `tools/beauty-shots/states.mjs`, which is outside my paths. Suggestion for the orchestrator: add a `settings-save-error` state, for example `?mock=demo#/settings` with the mock's `prefs.set` failing, then toggle one switch.

## What I checked

- `pnpm run check`: 0 errors, 0 warnings (svelte-check, tsc, licences).
- `pnpm run lint`: clean for my files (eslint and prettier --check on each changed file). The full lint run once flagged `e2e/tests/course-polish.spec.ts`, which belongs to another round; I did not touch it.
- `pnpm --filter @paigares/ui run test`: 15 files, 104 tests passed. `@paigares/i18n` tests: 11 passed.
- `pnpm run i18n:check`: 233 messages, keys, inputs and glossary clean.
- `node tools/behave-audit/index.mjs`: no count above the baseline.
- Chromium e2e through the shared lock: last run 120 passed, 1 failed. The failure is `screens.spec.ts:163` "Kurs header on a phone …", which is the Kurs screen of another round's work in progress. Every settings test passes, including the five new ones and the replaced pen-layout test. All four new behaviour tests failed on the base first (run under the lock before the fix).
- beauty-shots (`--screens settings`, own `--dist`), 32 shots: no cap, overflow 0, no console errors, smallest font 14 px, smallest target 48 px (40 px with the mouse at 1280 × 800), type sizes on ready shots [14, 16, 20, 26] (4 plus the H1, as in loop 0), 3 weights. One earlier shoot run captured an old build from a stale server on a shared port. I discarded it and took the shots again. Shots: /tmp/claude-0/s/148651424614/scratchpad/fresh/settings/polish-1/shots/
