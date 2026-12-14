# Library, polish 2 (after loop 1)

Result of loop 1: not passed (bar 9). Counted scores (Minimalismus/hell/dunkel/Praktikabilität): 412x915 8/8/8/7; 800x1280 8/7/7/7; 1280x800 8/8/8/7; r1 8/8/8/7. Uncalibrated (no anchors chosen yet).

I made four changes. All other suggestions either contradict the spec or `.ux-profile.md`, lie outside this round's paths, or are already in place. The reasons are below.

## The changes

1. **Course names in the text colour, not the accent** (Library.svelte, spec anatomy).
   - Findings: Rater 1 (titles in accent green) and Rater 2 (three tap signals per row: remove the accent colour or the chevron).
   - The chevron stays as the one resting affordance, because page-patterns (List) requires a resting affordance on clickable rows. The name now uses `var(--text)`.
   - The change applies to the Library only. `.screen-row .name` in base.css is shared with Kurs and Papierkorb, whose rounds run at the same time. Recommendation: move it to base.css once those rounds agree.
   - Checked: the computed colour of `.name` equals the body text colour (rgb(29, 36, 51) light). Screenshot ready-1280.
2. **The error state gets a heading, and Erneut versuchen becomes the primary button** (Library.svelte, de/en.json, spec behaves and copy).
   - Finding: Rater 2.
   - The error card now has the same structure as the empty state. The H2 is "Die Kurse ließen sich nicht laden" (en "The courses could not be loaded"), new key `library_error_title`. The body is "Deine Notizen sind auf diesem Gerät sicher." (en "Your notes are safe on this device."); `library_load_error` was shortened to this one sentence.
   - Retry is the only action in that state, so it is the filled primary button.
   - The words are the same as before, now split into two parts. Glossary check is clean, and there is no button "OK".
   - Checked: `#library-error` is an H2 inside `role=alert`, and the button has class `primary`. Screenshots error-1280 in light and dark.
3. **Phone empty and create states: the explanation sits directly above Kurs anlegen and the form** (Library.svelte, spec "Narrow line").
   - Findings: Rater 1 ("move the explanation text down to the Kurs anlegen button and form") and Rater 2 (the ~500 px gap between the card and the form at 412x915).
   - Below 600 px the free space now sits between the header and the text block. Before, it sat between the text block and the action. The explanation, the button and the form read as one group in the thumb zone.
   - Nothing changes from 600 px up.
   - Measured at 412x915 with touch, light and dark:
     - Empty state: text block at 673 to 803 px, button at 827 to 899 px (24 px apart; before, about 500 to 650 px apart).
     - Create state: text block at 540 to 670 px, form at 694 to 899 px.
   - e2e "puts the actions in the bottom 40 %" still passes. Screenshots empty-412 and create-412, light and dark.
4. **Spec updated to match** (docs/screens/library.md).
   - The anatomy now says "text colour; the chevron is the one resting affordance".
   - The narrow line now describes the grouping.
   - The `table.loadError` row and the copy table now have the new heading key and the primary retry button.

## Suggested changes not made, and why

- **Raw 2px at Editor.svelte:1088, the Praktikabilität cap:** `packages/ui/src/screens/Editor.svelte` is not in this round's paths; it belongs to the editor round and the app-integration workflow. The line has moved to about 1087 (`0 0 0 2px var(--border-strong)` in a box-shadow ring). The fix there is a token such as `var(--focus-width)` or a `calc` on `--space-*`. **The cap stays on every viewport until the editor round fixes it.**
- **Remove the "7 Kurse" count line** (both raters, copy-check): `.ux-profile.md` E3 and AC1 of the spec require a count line below 50 rows.
- **Turn "Zum Beispiel Theoretische Informatik" into a placeholder** (both raters): the spec's copy table says "helper text, not a placeholder", and vectorlab `labels` allows placeholders only for format hints. A placeholder also disappears on the first keystroke, so the example would be lost while typing.
- **Register the "Name des Kurses" field with a label in metrics** (both raters): the field has a visible `<label for>`, so its accessible name is "Name des Kurses". The empty string comes from tools/beauty-shots/metrics.mjs, which reads only `data-action`, `aria-label` or textContent. That tool is outside this round's paths. An input is not an action, so giving it an action id would put a fake entry in the control budget. Suggested fix in the tool: read the label from `el.labels[0]` as well.
- **Remove the chevrons; keep the card frame or the row dividers, not both** (Rater 1):
  - The chevron is now the one tap signal left (change 1), and page-patterns requires a resting affordance.
  - The frame and the dividers are the shared L1 list frame in base.css, used by Kurs and Papierkorb while their rounds run. Changing them for the Library alone would make the three lists differ.
- **Cap the list width at 800x1280** (Rater 2): the column is already capped by `--page-max` (840 px). At 800 px the row is 752 px wide; at 1280 px it is 776 px. Both lie in the 640 to 776 px range the rater names. A narrower cap only at medium width would need a new token and would make medium narrower than desktop.
- **Offline-state capture** (Rater 2): the spec's States table says offline does not apply in Test 1, because everything is local.
- **Slashed zero in the date** (ux-audit) and **same date on all demo courses** (ui-review): the UI font has no other zero, and the demo data is outside this round's paths.

## Checks

- `pnpm run i18n:check`: 221 messages, keys and glossary clean.
- `pnpm run check`: packages/ui with 0 errors and 0 warnings; licences allowed.
- `pnpm run lint` (ESLint and Prettier): clean.
- `pnpm --filter @paigares/ui test`: 11 files, 74 tests passed.
- e2e with Chromium (`pnpm exec playwright test --project=chromium` in e2e/): 14 of 14 passed, including axe light and dark and both phone tests.
- Screenshots: /tmp/claude-0/s/148651424614/scratchpad/rounds/library/polish-2/ (ready-1280, error-1280 and error-1280-dark, empty-412 and empty-412-dark, create-412 and create-412-dark).
