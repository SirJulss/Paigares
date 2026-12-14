# Papierkorb (trash), polish after loop 2

Changed files:
- `packages/ui/src/screens/Trash.svelte`
- `packages/ui/src/components/ConfirmDialog.svelte`. Only Trash.svelte uses it (`grep -rl ConfirmDialog packages/ui/src`), so no other screen changes.
- `docs/screens/trash.md`, sections Pattern: the dialog, the row layout and the figures.

No message keys, no registry entries, no shared styles changed. Every new value is a token. The breakpoints are the existing 599 px media query and one 359 px container query; the audit allows breakpoints.

## The changes

1. **The confirm dialog is a bottom sheet below 600 px and stays centred from 600 px up.** Both raters asked for this at 412x915.
   - Below 600 px: full width at the bottom, top corners `--radius-float`, safe-area bottom padding, and a hairline on top only.
   - It enters with `--motion-200` / `--ease-out` (transform and opacity). With reduced motion there is no animation.
   - The danger button stacks on top and Abbrechen sits lowest, nearest the thumb.
   - Measured at 412x915: the sheet spans y 678 to 915. Endgültig löschen is at y 783 and Abbrechen at y 843, both 48 px tall, so both are in the bottom 40 % (from y 549 down). At 360x800 the buttons are at y 668 and 728.
   - From 800 px up it stays centred (x 176 to 624 at 800, x 416 to 864 at 1280).
   - Abbrechen has first focus. Esc returns focus to the row ⋮ "Mehr zu „Vorlesung 8“" at every width.
2. **Phone rows use the tablet layout.** Rater 1 asked for name and meta stacked tightly, with Wiederherstellen centred.
   - On every width the name and meta stack on the left. Wiederherstellen and ⋮ are centred on the right across both lines.
   - Measured at 412 (de): the meta starts at y 138, directly under the name (114 to 138). Before, the gap was about 35 px. The actions are centred (y 134 to 182) in a row from y 102 to 213.
   - At 412 (en): row y 102 to 192.
   - 800 and 1280 are unchanged.
3. **A narrow fallback keeps the meta readable at 360 px, the profile's smallest width.** With change 2 alone, at 360 px (de) the left column was 81 px. "Vorlesung 8" broke into two lines and the meta took five lines (row height 177 px).
   - Fix: `.screen-frame` is now a size container. Below a 360 px list width the meta goes under the actions again, and the column gap drops to `--space-8`.
   - Measured at 360 (de): the name is on one line (y 126 to 150), the meta on two lines across the full width (y 162 to 204), and the row is 114 px tall.
   - At 412 the list is 378 px wide, so phones of 412 px and up get the stacked layout.
4. **Long words in the meta wrap.** Rater 2 said the phone meta line already reaches the card edge and asked about long course names. `.meta` now has `overflow-wrap: anywhere`, like the name, so a long course name cannot push past the frame. `overflow` is false at 360, 412, 800 and 1280 in de and en.
5. **The count line uses proportional figures, like the meta.** Rater 1 asked to turn off the slashed-zero and tabular look in prose. `.screen-count` now gets `font-variant-numeric: normal` on this screen, like the meta. The slashed zero itself is the default glyph of Atkinson Hyperlegible Next (see polish-2): there is no `zero` feature to turn off, and changing the font is a `packages/design` and plan decision.

## Skipped, and why

- **Removing the count line "1 Eintrag"** (both raters): profile exception E3 and the spec say lists below 50 rows show a count line instead of pagination. "Only once it paginates" contradicts E3 too. The rater's reason, a third type size, does not hold: the count line uses `--type-secondary`, 14 px, the same size as the meta. The metrics show 14/16/26 in the ready state, as before.
- **Replacing the row ⋮ with a trash icon or a labelled action** (rater 1): the spec and registry place `trash.purge` in the row ⋮ (`context`). The beauty-shots state `trash-confirm` (`tools/beauty-shots/states.mjs`, outside my paths) reaches the dialog through `.screen-row [aria-haspopup="menu"]` and the menu item, so the round could no longer capture the confirm state. Worth doing together with that tool.
- **Rater 2, "Wiederherstellen" also in the row ⋮:** it is not; the row ⋮ holds only Endgültig löschen. Nothing to remove.
- **Capturing both open menus, a long-list state near or above 50 rows, long names, and a trashed page with the plural count** (both raters, ux-audit, walkthrough, ui-review): states live in `tools/beauty-shots/states.mjs`, and the demo data lives in `packages/api`. Both are outside my paths. Still open since loop 0.
- **A lighter dark scrim** (rater 1): `--scrim` is a theme token in `packages/design/generated` (0.6 in dark, 0.5 in light), shared by every overlay. On phones the sheet now leaves the named row uncovered above it, and the dialog title names the item anyway.
- **Removing the list frame's border and surface** (rater 2): the spec names the L1 frame, and the Bibliothek and Einstellungen lists use the same shared `.screen-frame`. Changing it on one screen breaks the consistency between screens.
- **Stutter "Papierkorb" / "Der Papierkorb ist leer"** (copy-check): `e2e/tests/flows.spec.ts` and `e2e/app/app.test.ts` assert these texts, and `e2e/` is outside my paths.

## Checks

- beauty-shots, trash, de and en, 4 sizes, light and dark, against my own build (`polish-3/shots`, `polish-3/shots-en`): 80 shots, 0 caps, 0 overflow, 0 console errors.
  - Smallest target: 48 px with touch, 40 px with a mouse.
  - Type sizes: ready 14/16/26, empty and error 16/26, confirm 14/16/20/26, loading 26.
  - Weights: 400/500/600. Controls at rest: at most 2. All unchanged from loop 2.
- Looked at: ready at 412 and 360, and confirm at 412 dark.
- Geometry and focus script (`polish-3/pw/geo.mjs`, output in `polish-3/geo.txt`) at 360, 412, 800 and 1280, de and en: the numbers above. Esc returns focus to the row ⋮. 0 page errors.
- axe (`polish-3/axe.txt`): ready, empty, error and confirm at 412x915 and 1280x800, light and dark: 0 violations.
- `pnpm run check`: exit 0. `pnpm run lint`: exit 0.
- `pnpm --filter @paigares/ui test`: 11 files, 73 tests passed.
- `pnpm run i18n:check`: 226 messages, keys match, glossary clean.
- behave-audit: rawPxLength 0, no count rose above the baseline.
- e2e: `npx playwright test --project=chromium` in `e2e/`: 14 of 14 passed. I ran it directly because `pnpm run e2e -- --project=chromium` passes the `--` through and also runs WebKit, which is not installed.
- Note for other rounds: the `vite preview` lock refuses a second preview of the project ("Found another Vite preview process"). That explains earlier ERR_CONNECTION_REFUSED runs. My own preview used `--bypass-lock` on port 4391 and is stopped.
