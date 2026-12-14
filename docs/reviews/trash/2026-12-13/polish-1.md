# Papierkorb (trash), polish after loop 0

Files changed: `packages/ui/src/screens/Trash.svelte`, `packages/i18n/messages/{de,en}.json` (keys `trash_load_error`, new `trash_load_error_title`, en `trash_item_meta`, en `trash_course_meta`), `docs/screens/trash.md`. No shared component or style was touched; every override is scoped to Trash.svelte and uses tokens only.

## The five changes

1. **Focus returns after the confirm dialog.** Finding: after Esc or Abbrechen in Endgültig löschen, focus fell to BODY because the trigger was a menu item that had already closed (ux-audit, accessibility-review, ui-review, walkthrough). Change: the screen keeps the ⋮ that opened the dialog and its row index. On close it focuses that ⋮. If the row is gone after a purge, it focuses the row now in that place, or the H1 when the list is empty. Papierkorb leeren returns to the header ⋮. ConfirmDialog stays unchanged, because other screens use it.
2. **The row ⋮ has a tooltip.** Finding: `tooltip="none"` on the row ⋮ broke the profile rule that every icon-only button has a real tooltip (ux-audit, ui-review). Change: removed `tooltip="none"`. The list frame on this screen now uses `overflow: visible`, so the tooltip is not clipped. Trash rows are not links, so the frame has no hover fill to clip.
3. **Date written out, English meta in the future tense.** Finding: "deleted on 12/01/2027" is ambiguous and reads as past (ux-audit, copy-check, ui-review); rater 1 asked for the date written out. Change: the screen formats the purge day with `Intl` and `month: 'long'`: "wird am 12. Januar 2027 gelöscht", "will be deleted on 12 January 2027". `lib/format` belongs to the app-integration workflow, so the formatter lives in the screen.
4. **Empty and error states have no frame, the error has a heading, one text inset.** Findings: rater 1 wanted a heading on the error card, one inner inset in every state, and no card around the empty hint. Rater 2 wanted no frame on empty or error and text at the rows' 16 px inset. Change: both states are a plain section on the background with `--space-16` padding, which matches the rows' text inset (it was 24 px). The error now has the heading "Der Papierkorb lässt sich nicht laden" / "The trash can’t be loaded". Its body is shortened to "Deine Notizen sind auf diesem Gerät sicher." so the heading is not repeated.
5. **Wiederherstellen on the title line on the phone.** Finding: rater 2 noted that at 412x915 Wiederherstellen took its own third line in every row. Change: the row is a two-column grid. Name and actions share the first line. The meta sits under the name, and on compact widths (below 600) it runs full width under the actions too. At 412 the row height drops from 117 to 93 px. At 800 and wider the row stays 72 px, with the actions centred.

## Skipped, and why

- **Slashed zero off:** the zero in Atkinson Hyperlegible Next is slashed in both proportional and tabular figures (I tried `font-variant-numeric: normal` in a render; the zero stayed slashed), and the font is chosen for that legibility. Changing it means a font-feature decision in `packages/design`, outside these paths. Writing the date out leaves one zero ("2027").
- **48 px targets on 1280x800:** `--size-target` is already 48 px under `any-pointer: coarse` (tokens.css). beauty-shots runs 1280x800 without touch, so 40 px there is correct by profile exception E5. The density already comes from the input kind, not the width.
- **Header and row ⋮ contents:** the spec puts Endgültig löschen in the row ⋮ (context) and Papierkorb leeren in the header ⋮. The new tooltip names each one ("Mehr zu „Vorlesung 8“"). Making Endgültig löschen a labelled row control would add a second text button per row against the spec's control budget.
- **Confirm dialog order and bottom sheet:** ConfirmDialog is shared with the other screens, and the finding is not specific to this screen. The stacked phone order (danger on top) and a bottom sheet would change every screen's dialog. This is left for a component-level decision.
- **Skeleton in the ready layout, reserved header ⋮ slot:** a good next candidate, but the loading state is the least seen. The five above had more effect per effort.
- **Demo data with a trashed page:** the mock data lives in `packages/api`, which belongs to the app-integration workflow. Still open: the spec's Ready state needs a page row in `?mock=demo`.
- **One right edge for row ⋮ and header ⋮:** left for later. It needs a change to the shared row padding in base.css.

## Checks

- Renders: `tools/beauty-shots` for trash, de and en, all four sizes, light and dark (`polish-1/shots`, `polish-1/shots-en`), 0 caps hit. I looked at ready 412 and 1280 (dark), en ready 800, error 1280 dark, and empty 412.
- Flow (`polish-1/pw/flow.mjs`, `polish-1/flow.txt`) at 412 touch and 1280 mouse: the row ⋮ shows its tooltip on keyboard focus. Focus goes back to the row ⋮ after Esc and after Abbrechen, and to the header ⋮ after Esc in Papierkorb leeren. After a purge, focus is on the H1 and the empty state shows. No console errors.
- axe (`polish-1/axe.txt`): ready, empty, error and confirm at 412 and 1280, light and dark: no violations.
- `pnpm --filter @paigares/ui check`: 0 errors and 0 warnings; licences OK. The root `pnpm run check` fails in `packages/api` (`src/tauri.test.ts`, the ErrorCode type). That package belongs to the app-integration workflow; this run did not change it.
- `pnpm run lint`: clean (ESLint and Prettier).
- `pnpm --filter @paigares/ui test`: 11 files, 74 tests passed.
- `pnpm run i18n:check`: 220 messages, keys match, glossary clean. Paraglide recompiled.
- e2e: `pnpm run e2e -- --project=chromium` passes the `--` through to Playwright, so WebKit (not installed) also runs and fails. Running `npx playwright test --project=chromium` in `e2e/` passed 14 of 14.
