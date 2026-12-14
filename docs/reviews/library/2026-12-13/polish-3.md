# Library, polish 3 (after loop 2)

Result of loop 2: not passed (bar 9). Counted scores (Minimalismus/hell/dunkel/Praktikabilität): 412x915 8/8/8/8; 800x1280 9/9/9/8; 1280x800 9/9/9/8; r1 9/9/9/8. No caps. Uncalibrated (no anchors chosen yet).

I made four changes. Most of the other suggestions conflict with `.ux-profile.md` E3, the design system's date format or the font, or they need files outside this round's paths. A fifth change would have had to be one of those, so I left it out. The reasons are below.

## The changes

1. **Phone error state uses the empty state's placement** (Library.svelte).
   - Findings: Rater 2 ("one placement for the empty and error states; anchor the error card at the bottom with a full-width Erneut versuchen") and Rater 1 (also asks for one placement for empty and error).
   - The error section has the same structure as the empty state now: a `.copy` block (heading and sentence) and a `.foot` block (the button). The phone rules (below 600 px) now apply to the shared class `.anchored` instead of `.empty`. Both states put the card right above a full-width action at the foot of the page.
   - From 600 px up nothing moves: the button sits inside the card, 24 px under the text, as before (`.foot` has the same 24 px top margin as the old `.actions`).
   - The raters disagreed on where the card goes. Rater 1 wanted it under the title with only the action at the bottom. Rater 2 wanted the error card at the bottom. I followed Rater 2: Rater 1's layout would bring back the gap of about 500 px between the explanation and the button that both raters criticised in loop 1.
   - Measured at 412x915 (touch, light and dark): error card 721 to 827 px, Erneut versuchen 851 to 899 px, full width (380 px). This matches the empty state (card 697 to 827, Kurs anlegen 851 to 899). At 800x1280 and 1280x800 the card is at 89 to 145 and the button at 169.

2. **Phone create form: Kurs anlegen stays full width, with Abbrechen under it as a text button** (CourseCreateForm.svelte).
   - Findings: Rater 1 ("keep the submit Kurs anlegen at the same full width and place as the empty-state CTA, Abbrechen as a text button below or beside it") and Rater 2 ("keep Kurs anlegen in the same place and at the same width it had before the tap").
   - Below 600 px the form's buttons become a single-column grid with an 8 px gap (`--space-8`). Kurs anlegen is 380 px wide, the same as the button before the tap. Abbrechen is the existing ghost (text) button under it.
   - The focus order is unchanged: field, Kurs anlegen, Abbrechen. From 600 px up the buttons stay side by side.
   - The change is in the component itself because the finding is about the form's buttons. Only the Library uses this component, so no other screen changes. The form opened from ⋮ gets the same layout on phones.
   - Measured at 412x915: Kurs anlegen at 795 to 843 px, Abbrechen at 851 to 899 px, where the button sat before the tap. Kurs anlegen therefore sits 56 px higher than before the tap. Keeping it in exactly the same spot would need Abbrechen above it, which breaks the order of reading and focus. Rater 1 offered "below" as an option.
   - Not done:
     - Rater 1's suggestion to drop the "Noch keine Kurse" card while the form is open. Rater 2 asked for the opposite, to move the form into the card.
     - I kept the card as it is. The spec puts the explanation and the action in one group, and both raters accepted that grouping in loop 2.

3. **Evidence: Kurs anlegen from ⋮ with courses, and the phone create state with the keyboard open** (shots; spec States table).
   - Findings: Rater 1 and Rater 2 (capture ⋮ > Kurs anlegen with a filled library on every viewport), and Rater 1 (the phone create state with the keyboard open).
   - Shots in light and dark at 412x915, 800x1280 and 1280x800: `create-menu-*`. With the keyboard open, simulated by a 412x585 viewport (915 minus a 330 px keyboard): `library-create-keyboard-412x585-light.png` and `library-create-menu-keyboard-412x585-light.png`.
   - What they show:
     - From ⋮, the form is the first row of the list frame, above the courses. The count line stays above it.
     - With the keyboard open on the phone, the card, the field and both buttons still fit without scrolling. The field sits at 364 to 412 px and Kurs anlegen at 465 to 513 px.
   - The spec's States table now lists `library-create-menu` and `library-create-keyboard`. tools/beauty-shots/states.mjs is outside this round's paths: the orchestrator or the tool's owner needs to add these two states there so that future loops capture them on their own.

4. **Spec updated** (docs/screens/library.md):
   - The narrow line now covers the shared placement of the error state and the full-width form buttons.
   - The `table.loadError` row now says the error state sits at the foot of the page below 600 px.
   - The States table has the two new rows.

## Suggested changes not made, and why

- **Remove the "7 Kurse" count line** (both raters) or **show it only above 50 rows** (Rater 2):
  - `.ux-profile.md` E3 says lists below 50 rows show a count line instead of pagination.
  - AC1 of the spec requires the count line.
  - Removing the count line would also fix the stutter of "Kurse" above "7 Kurse" (ux-audit, copy-check). Only the owner can change E3.
- **Turn off the slashed zero in the meta date** (both raters, ux-audit, ui-review):
  - I checked the font file (Atkinson Hyperlegible Next, Latin cut). Its GSUB has only `ccmp`, `frac`, `locl`, `pnum` and `tnum`. The only zero glyphs are `zero` and `zero.tf`, and both are slashed. No CSS feature can switch to a plain zero.
  - The plan picks the font for its legibility, and the slashed zero is part of that design.
- **Shorter written date "6. Dez."** (Rater 1):
  - ux-design-system.md §6 "Formats" fixes the date as "15.12.2026" (through Intl), and that document decides texts.
  - `formatDate` lives in `packages/ui/src/lib/format.ts`, which belongs to the app-integration workflow.
  - Owner question: allow "6.12.2026" without leading zeros (fewer zeros, still the design system's numeric form) or a written-out date in row meta lines?
- **Drop the outer list frame or the row dividers** (Rater 1): both come from the L1 list frame in base.css, which the Kurs and Papierkorb lists share while their rounds run. Changing it for the Library alone would make the three lists differ.
- **Register the course-name input with an action id** (Rater 1):
  - An input is not an action. An action id would add a fake control to the budget count.
  - The field has a visible `<label for>`, and its accessible name is "Name des Kurses".
  - The empty label in metrics.json comes from tools/beauty-shots/metrics.mjs, which does not read `el.labels`. That tool is outside this round's paths. The fix belongs there.
- **Stutter Kurs/Kurse in the empty state and form** (copy-check, ux-audit):
  - A new body sentence without "Kurs" would change `library_empty_body`.
  - e2e/tests/library.spec.ts checks that sentence verbatim in German and English, and e2e/ is outside this round's paths, so I left the copy as it is.
  - Suggested wording for a later change (both languages together, with the test): "Für jede Vorlesungsreihe einen. Die Notizen bleiben auf diesem Gerät." / "One for each lecture series. Your notes stay on this device."
- **All seven demo courses have the same date** (ui-review, walkthrough): the MockBackend's demo data is in packages/api, which belongs to the app-integration workflow.

## Checks

- `pnpm run check`: 0 errors and 0 warnings in packages/ui (205 files); licences allowed.
  - A first run reported one error in `src/screens/Editor.svelte` (`editor_title_fallback` missing). Another workflow was editing that file at the time; the error was gone on the next run.
- `pnpm run lint` (ESLint and Prettier): clean.
- `pnpm --filter @paigares/ui test`: 11 files, 73 tests passed.
- `pnpm run i18n:check`: 226 messages, keys and glossary clean. No message changed in this polish.
- e2e with Chromium: 14 of 14 passed.
  - I ran it as `pnpm exec playwright test --project=chromium` in e2e/, because `pnpm run e2e -- --project=chromium` passes the `--` through and also runs WebKit.
  - A first run failed the three flow tests: the form stayed open after Enter. Another workflow was editing the editor at the time. A fresh build of the same tree created the course and opened the editor, and the rerun passed all 14.
- axe-core on demo, empty and fail at 412x915 and 1280x800, light and dark: no violations.
- behave-audit: no count above the baseline; rawPxLength 0.
- Screenshots (26 files): /tmp/claude-0/s/148651424614/scratchpad/rounds/library/polish-3/
  - `empty-*`, `create-*`, `error-*` and `create-menu-*` at 412x915, 800x1280 and 1280x800, light and dark.
  - The two keyboard shots at 412x585.
