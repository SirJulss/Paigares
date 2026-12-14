# Papierkorb (trash), polish after loop 1

Changed files: `packages/ui/src/screens/Trash.svelte`, `packages/i18n/messages/{de,en}.json` (new key `trash_more`) and `docs/screens/trash.md`. I did not touch any shared component, any shared style or any other screen. Every override is scoped to Trash.svelte and uses tokens only. The one raw value is a `1px` hairline, which the audit allows.

## The cap from loop 1 is already gone

The behave-audit hit `rawPxLength` in `Editor.svelte:1088` no longer exists in the working tree. The editor round changed it to a token. `node tools/behave-audit/index.mjs` now reports `rawPxLength: 0` and "No count rose above the baseline". Editor.svelte is outside my paths, so I did not edit it. The Praktikabilität <= 7 cap therefore no longer applies.

## The five changes

1. **The header ⋮ and the row ⋮ share one vertical axis.** Findings: both raters, and ux-audit (cosmetic): the two ⋮ were 9 to 10 px apart. Change: the header ⋮ sits in a `.more` wrapper with `margin-inline-end: calc(var(--space-8) + 1px)`. That is the row's end padding plus the frame's hairline. Measured left and right edges of the header ⋮ and the row ⋮: 339 to 387 and 339 to 387 at 412, 719 to 767 and 719 to 767 at 800, 979 to 1019 and 979 to 1019 at 1280.
2. **The header ⋮ names what it holds.** Findings: rater 1 said a newcomer cannot guess what is behind it, and rater 2 asked for its purpose to be visible. Change: a new message `trash_more`, "Mehr zum Papierkorb" / "More for the trash". It is the accessible name, the tooltip and the menu label, and it matches the row's "Mehr zu „Vorlesung 8“". The action id and its registry placement stay `more.open`, so e2e and the budgets are unchanged.
3. **Empty and error states start on the content's left edge, and their heading adds no type size.** Findings: both raters (the heading was indented 16 px, with up to five left edges on 412), and the ratchet cap (the error state used 16, 20 and 26 px). Change: the plain message has no padding. Its heading uses `--type-label`, the row name's style, and its top margin is `--space-16`, the same as the count line. Measured: the h2 starts at x = 16, 24 and 252 at 412, 800 and 1280, which is exactly where the count line and the frame start. The error and empty states now use the sizes 16 and 26 only, back to the loop-0 level, which lifts the consistency cap.
4. **The loading skeleton takes the ready layout.** Findings: rater 2 and ux-audit. The skeleton had no count line, no action column, rows of the wrong height, and sat about 37 px above the list, so the list jumped down when it arrived. Change: after 100 ms the screen shows a count-line placeholder and three `screen-row` skeleton rows. They have name and meta bars in line boxes of the real type and an empty action column of `--size-target` height. All of it is `aria-hidden` inside the busy section. Measured loading against ready: the count line is at 72 to 93 in both, the frame starts at 101 in both, and the rows are 93 or 94 px against 93 at 412 and 72 or 73 against 72 at 800 and 1280. The extra pixel is the separator between rows.
5. **Proportional figures in the meta line.** Findings: both raters and ux-audit. '2027' looked like a different face. Change: `.screen-row .meta` on this screen sets `font-variant-numeric: normal` instead of the shared `tabular-nums`. The font has `tnum` and `pnum` but no `zero` or stylistic-set feature. The slashed zero is the default glyph of Atkinson Hyperlegible Next: I checked the GSUB table with fontTools, and `zero` and `zero.tf` both have the slash. The tabular widths (for example the 1 at 632 against 407 units) were what made the figures look spaced apart, and that is gone. The slash stays. Removing it would mean changing the font in `packages/design` and the plan's font choice, which is outside these paths. The empty text "30 Tage" already used proportional figures.

## Skipped, and why

- **Editor.svelte:1088 token:** already fixed by the editor round, see above. It is not my path either way.
- **Keeping the header ⋮ slot during loading:** the H1 is `flex: 1` after the back button, so the ⋮ appearing does not move anything. The measured H1 starts at x = 60 in every state. The spec shows the ⋮ only when items exist, and an invisible placeholder control would add nothing.
- **One button order in the confirm dialog** (phone stacks the danger action on top): ConfirmDialog is shared with every screen's confirmations, and other rounds run on it at the same time. The finding is about the component, not this screen, so it needs a decision for all dialogs. Left open as a component finding.
- **Capping the row width on 800x1280:** the page already has `--page-max` (840 px). A narrower list than the header would add a fourth left/right edge, against the alignment fixes above.
- **Stutter "Papierkorb" / "Der Papierkorb ist leer":** the e2e flows (`e2e/tests/flows.spec.ts` lines 157, 227 and 275, and `e2e/app/app.test.ts`) assert these exact texts, and `e2e/` is outside my paths. With the heading now in the label style, the repetition carries less weight. Still open: a rewording such as "Hier liegt nichts" needs the e2e texts changed in the same change.
- **A long-title state at 412 and a trashed page in `?mock=demo`:** states live in `tools/beauty-shots/states.mjs` and the demo data in `packages/api`, both outside my paths. Still open from loop 0.

## Checks

- beauty-shots for trash, de and en, all four sizes, light and dark (`polish-2/shots`, `polish-2/shots-en`): 40 + 40 shots, 0 caps, 0 overflow, smallest target 48 px with touch and 40 px with a mouse. The first build ran before Paraglide had the new key and threw "(void 0) is not a function". The rebuild is clean, with no page errors. I looked at ready 412, loading 412, empty 412 and error 1280 dark.
- Geometry script (`polish-2/pw/geo.mjs`) at 412, 800 and 1280: the numbers above.
- Flow (`polish-2/flow.txt`) at 412 touch and 1280 mouse:
  - The row ⋮ tooltip shows on focus.
  - Focus returns to the row ⋮ after Esc and after Abbrechen.
  - After Esc in Papierkorb leeren, focus returns to the header ⋮, now named "More for the trash".
  - After a purge, focus is on the H1 and the empty state shows.
  - No console errors.
- axe (`polish-2/axe.txt`): ready, empty, error and confirm at 412x915 and 1280x800, light and dark: no violations.
- `pnpm run check`: passes; svelte-check found 0 errors and 0 warnings in 205 files, and the licence check passed.
- `pnpm run lint`: passes (ESLint and Prettier).
- `pnpm --filter @paigares/ui test`: 11 files, 73 tests passed.
- `pnpm run i18n:check`: 225 messages, keys match, glossary clean.
- behave-audit: no count rose above the baseline.
- e2e: `pnpm run e2e -- --project=chromium` still passes the `--` to Playwright. WebKit therefore ran too, and its 14 tests failed because WebKit is not installed; all 14 chromium tests passed. `npx playwright test --project=chromium` in `e2e/`: 14 of 14 passed. One run in between failed because another workflow's server held port 4173; the repeat passed.
