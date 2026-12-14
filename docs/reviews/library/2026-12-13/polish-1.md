# Library, polish 1 (after loop 0)

Result of loop 0: not passed (bar 9). Counted scores (Minimalismus/hell/dunkel/Praktikabilität): 412x915 8/7/7/8; 800x1280 8/8/8/8; 1280x800 8/8/8/8; r1 8/8/8/8. Uncalibrated (no anchors chosen yet).

## The five changes

1. **Focus goes back to what opened the menu or the form** (Floating.svelte, Library.svelte).
   - Findings: accessibility-review (Esc in the open ⋮ menu leaves focus on the body) and walkthrough (Esc in the Kurs anlegen form leaves focus on the body).
   - Cause in Floating: the close cleanup checked `panel.contains(document.activeElement)`. By the time it ran, the panel had already left the document and the focus had fallen to the body, so it never restored. Floating now remembers whether it held the focus (focusin and focusout; a focusout without a new target counts as removal) and gives the focus back to the trigger in that case too. This is a fix to the shared component itself, so every Floating menu or popover gets it. Nothing changes when the focus was never inside the panel (pen use in the editor).
   - Library: Esc or Abbrechen in the form now focuses Kurs anlegen in the empty state, or Mehr when the form was opened from the menu.
   - Checked in Chromium at 1280x800: Tab, Enter, Esc gives focus on Mehr, and a second Enter opens the menu again. From the menu, Kurs anlegen then Esc gives focus on Mehr. At 412x915 with touch in the empty state, Kurs anlegen then Esc gives focus on Kurs anlegen.
2. **The list no longer jumps when it loads** (Library.svelte).
   - Finding: Rater 2 (the count line appears late and pushes the list 37 px).
   - The count line itself stays. `.ux-profile.md` E3 requires a count line below 50 rows, so removing "7 Kurse" (Rater 1, Rater 2's first option, copy-check) would break the profile. Instead the loading state keeps an empty, aria-hidden count line.
   - Checked with `?mock=demo&latency=3000`: the frame's top is at 101 px with the skeleton and at 101 px with the rows.
3. **Empty state on phones: the frame hugs its text, and the action sits in the thumb zone** (Library.svelte, spec "Narrow line").
   - Finding: both raters (the stretched card at 412x915).
   - I took Rater 1's version. Below 600 px the frame look moves from the section to the text block, which ends after the two sentences. Kurs anlegen (and the form once it is open) sits full width at the foot of the page, outside the frame.
   - I tried Rater 2's "keep the button in the card" first. It broke e2e `library.spec.ts`, "puts the actions in the bottom 40 %, in reach of the thumb", and the spec's thumb-reach rule, so I dropped it.
   - From 600 px up nothing changes: the button stays inside the frame. Only the frame's own tokens are used (border, radius-float, surface, edge-highlight).
   - Checked: screenshots at 412x915 in light and dark and in the create state. Frame height is 128 px (it was the full viewport); the button is at the bottom.
4. **The date in the meta line reads as text, not as a table cut** (Library.svelte, spec anatomy).
   - Findings: both raters and ui-review (the date looks like a code font).
   - The face was never the mono font. It was the UI font, Atkinson Hyperlegible Next, set in tabular figures: `tnum` in base.css, and tabular is also this font's default, which has a `pnum` feature. The meta line on this screen now uses `proportional-nums`.
   - The slashed zero stays. I checked the font's GSUB: Atkinson Hyperlegible Next has only the slashed zero (`zero`, `zero.tf`), so no setting inside the design system removes it.
   - The change is scoped to the Library, because `.screen-row .meta` in base.css is shared with Kurs and Papierkorb, whose rounds run at the same time. Recommendation: move it to base.css once those rounds agree.
5. **No shortcut hint in the ⋮ menu where the main pointer is a finger or pen** (Menu.svelte).
   - Findings: both raters (the "Strg+," hint at 412x915 and 800x1280).
   - `@media (pointer: coarse)` hides the kbd column. A convertible with a mouse or touchpad as its main pointer keeps the hint.
   - Checked at 412x915 with touch: the kbd is `display: none`.

## Also changed in the spec (docs/screens/library.md)

- AC4 now matches the DOM order: the first Tab reaches ⋮ (Mehr), the second reaches the first row. It also adds: "Esc in the menu or form returns focus to what opened it". Moving Mehr behind the list would break the reading order, so the spec was wrong, not the screen. This is the walkthrough finding.
- The `table.loading` row now says the count line's place is kept. The narrow line and the anatomy describe changes 3 and 4.

## Suggested changes not made, and why

- **Drop the "…" from Einstellungen:** the `action_settings` label is shared with the editor's ⋮ menu, and the editor spec (docs/screens/editor.md, not my path) lists "Einstellungen…". The ellipsis also follows the platform convention (macOS "Settings…"). Left for the owner or the editor round.
- **48 px menu items and ⋮ at 1280x800 on a convertible:** already in place. `--size-target` becomes 48 px under `(any-pointer: coarse)`, and the menu items and IconButton use it, as r1 shows. The 1280x800 profile is mouse only, and AC5 asks for 40 px there.
- **Remove the "7 Kurse" count line, or reword it against the repetition of "Kurse" (copy-check):** E3 of `.ux-profile.md` and AC1 require it. The jump is fixed instead (change 2).
- **Course titles in the text colour instead of the accent:** the spec's anatomy says "link colour" (page-patterns, List). It was not among the five with the most effect, so it is left for the next loop if the raters repeat it.
- **Drop the card border or the row dividers:** this would change the shared L1 list frame of Kurs and Papierkorb (base.css). Not done in this loop.
- **Course-name field registered with the label "":** the field has a visible `<label for>`. The "" comes from tools/beauty-shots/metrics.mjs, which reads `aria-label` or textContent and not `<label>`. That is outside my paths. Adding a duplicate aria-label only to satisfy the tool would be noise.
- **Capture the create state with existing courses and an offline state:** a note for the next shooting round. Offline does not apply in Test 1 (spec, States).

## Checks

- `pnpm --filter @paigares/ui check` (svelte-check, tsc, licences): 0 errors, 0 warnings.
- `pnpm run check`: fails only in `packages/api` (`src/tauri.test.ts` line 101, ErrorCode type). That package belongs to the app-integration workflow and I did not touch it.
- `pnpm run lint` (ESLint and Prettier): clean.
- `pnpm --filter @paigares/ui test`: 11 files, 74 tests passed.
- `pnpm run i18n:check`: 220 messages, parity and glossary clean. No message changed.
- e2e with Chromium only (`playwright test --project=chromium`): 14 passed, twice in a row.
  - Earlier runs had one flaky editor flow test each time, and a different one each time: a missing trace zip, then `.stage` aria-busy. Both come from the editor and engine work of the concurrent workflows, not from this screen.
  - `pnpm run e2e -- --project=chromium` passes the `--` through literally and also runs WebKit, which is not installed.
- Screenshots: /tmp/claude-0/s/148651424614/scratchpad/rounds/library/polish-1/ (ready-1280, empty-412, empty-412-dark, create-412, menu-412).
