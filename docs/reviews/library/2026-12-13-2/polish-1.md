# Bibliothek, fresh round, polish 1 (after loop 0)

## Changes

1. **One create layout at the first start and from ⋮** (rater 1: field width in empty-create, leftover heading, same submit place on the phone; rater 2: one layout for both create states, button at the foot on the phone, inline on tablet and desktop).
   - `packages/ui/src/screens/Library.svelte`: the first-start form no longer sits inside the message with the heading "Noch keine Kurse". It is the same `.create-row` as from ⋮ (16 px padding), labelled "Kurs anlegen" for the region. The `max-width: 65ch` on the form is gone, so the field fills the frame's inner width (equal gaps left and right).
   - On a phone the list frame becomes `anchored` while creating from ⋮: the count line and rows hide, the field sits in a surface under the title, and Kurs anlegen (full width) and Abbrechen sit at the foot, in the same place as at the first start. The list returns with Abbrechen, and focus goes back to ⋮ as before.
   - `packages/ui/src/components/CourseCreateForm.svelte`: removed the now unused `intro` snippet prop.
2. **One 16 px text inset** (rater 1: empty, error and create cards jumped from 33 to 41 px on the phone and from 589 to 597 px on r1). The Library scopes `.screen-message` padding to 16 px, and the phone message surface (`.copy`, `.fields`) uses 16 instead of 24. Rows, the empty and error messages and the form label now start at the same x. `base.css` is unchanged, so other screens are not affected.
3. **Course list in thumb reach on the phone** (rater 2, 412x915). Below 600 px the page is a full-height column and the count line takes `margin-top: auto`, so the 7 rows end at the page's bottom margin and the first row starts at about 43 % of the height. A longer list scrolls as before. The loading skeleton sits in the same place, so the rows land where the skeleton was.
4. **Report finding (cosmetic):** `docs/screens/library.md` now gives the English `course_meta` example as "last changed 12 Dec 2026", which is what the screen prints. The spec text for Kurs anlegen, the inset and the phone layout is updated to match changes 1 to 3.

## Skipped, and why

- **Slashed or dotted zero in dates** (both raters): owner exception E7 in `.ux-profile.md` (13 December 2026). The slashed zero is intended and the font has no other zero.
- **Relative dates ("gestern")** (rater 1, "consider"): the spec's copy table fixes the absolute date ("zuletzt am 12.12.2026"). This is a copy change for a later round, not a fix.
- **Remove the count line "7 Kurse"** (both raters): exception E3 in `.ux-profile.md` and acceptance criterion 1 of the spec require the count line below 50 rows.
- **48 px targets at 1280x800** (rater 1): that viewport is mouse-only. Exception E5 and acceptance criterion 5 set 40 px for a mouse. `--size-target` already switches to 48 px for coarse pointers and pens, which is why r1 and the touch sizes measure 48.
- **Narrower column at 800x1280** (rater 2): the column already follows `--page-max` (840 px). At 800 it is 752 px wide, narrower than on desktop. A further cap would make the tablet column narrower than the desktop one and pull the list away from ⋮ at the right edge.

## Tests (failing first)

- New `e2e/tests/library-layout.spec.ts`, run before the change: all 7 tests failed.
  - At 412x915, 800x1280 and 1280x800: the create form has the same field x and width and the same submit x at the first start and from ⋮; on the phone the submit is also at the same y, in the bottom 40 %; "Noch keine Kurse" is gone while creating.
  - At the same three sizes: the empty heading, the error heading and the form label start at the same x as the course names.
  - At 412x915: the first row starts at or below 40 % of the height, the last row ends within 40 px of the bottom, no vertical overflow.
- `e2e/tests/screens.spec.ts`: the first-start create test no longer expects the heading in the form surface; it keeps the checks for the field near the top and the buttons at the foot.

## Checks

- `pnpm run check`: 0 errors, 0 warnings.
- `pnpm run lint`: ESLint and Prettier clean.
- `pnpm --filter @paigares/ui run test`: 15 files, 104 tests passed.
- `pnpm run i18n:check`: 233 messages, keys match, glossary clean (no message changed).
- `node tools/behave-audit/index.mjs`: no count above the baseline.
- Chromium e2e through the shared lock: 96 passed, 1 failed. The failing test is `screens.spec.ts:294` "Einstellungen at 800 × 1280 › Gesten sits as close to its first switch as Stifte to its card". It belongs to the Settings round's work in progress and does not touch the Bibliothek. All Library, flows and library-layout tests pass.
- beauty-shots (`--screens library`, own dist): 58 shots, 0 caps hit, no overflow. Smallest target is 48 on touch sizes and r1 and 40 at 1280x800. Controls at rest are unchanged (ready 1, empty 2). Create states now use 3 type sizes (14, 16, 26) instead of 4. I looked at the ready, create, create-from-menu, create-keyboard and empty shots at 412x915 and the create shot at 800x1280.
