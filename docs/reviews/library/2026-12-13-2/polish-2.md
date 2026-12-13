# Bibliothek, fresh round, polish 2 (after loop 1)

## Changes

1. **The list no longer moves when it arrives, on every size** (report finding in ux-audit.md and ui-review.md, not cosmetic; rater 1 item 3).
   - `packages/ui/src/screens/Library.svelte`: the skeleton rows are now a `ul` of `li` in the list frame, so they get the same hairline dividers as the course rows. Each skeleton row has the course row's padding (12/8/12/16) and two lines with the line heights of the name (`--type-label`) and the meta line (`--type-secondary`), each with its 12 px bar centred. A skeleton row is now 72 px plus its divider, the same as a course row (it was 72 px with no dividers, so rows 2 and 3 were 1 px off and the frame was shorter).
   - On the phone the list now starts under the title (see change 2). The count line and the frame's top edge stay where the skeleton put them; the list only grows downwards, as it already did on the tablet and desktop.
2. **Phone, ready state: list under the title, newest first** (rater 1 item 1, option "drop the bottom anchoring and keep newest first at the top"; rater 1 item 2; rater 2 item 4).
   - Below 600 px the count line and the list are no longer pushed to the foot. The empty band under the title is gone, the newest course ("Theoretische Informatik") is the first row and is visible without scrolling at any list length (a long list scrolls from the top, like on the other sizes), and the empty, error and create states (all surfaces under the title) and the ready state now start in the same place, so the jump from the first start to the list is gone.
   - Trade-off: the top rows are no longer in the bottom 40 %. The rows are list content, not controls, and the thumb-reach row of the rubric counts M controls. The skeleton could not match a bottom-anchored list without knowing the number of courses in advance, and reversing the order only on phones would break "newest change first" (acceptance criterion 1) and the reading and focus order. I picked the option rater 1 offered.
3. **Kurs anlegen from ⋮ sits above the count line** (rater 1 item 4, 800x1280, 1280x800, R1).
   - The form now has its own frame (`.creating`, 16 px under the header) above "7 Kurse", instead of being the first row of the list frame. The count line stays right above its list. On the phone nothing changes for the user: the form's frame takes the list's place (count line and list hidden), so it looks and sits exactly as at the first start, and both return with Abbrechen.
4. **Spec** `docs/screens/library.md`: the Kurs anlegen placement from ⋮, the narrow line (list under the title, why) and `table.loading` (skeleton rows with the rows' height, inset and dividers; the count line, the frame top and the first three rows do not move) now describe the screen as built.
5. **Test fix (race, not a product change)** `e2e/tests/flows.spec.ts`, "with the keyboard alone": the test pressed Tab right after `goto('/')`, before the first start was rendered, so under load the first Tab landed on the body (3 of 4 serial runs failed on this machine). It now waits for Kurs anlegen to be visible before tabbing. The product's tab order is unchanged (⋮, then Kurs anlegen).

## Skipped, and why

- **Slashed zero in the dates** (rater 1 item 5, rater 2 item 1): owner decision E7 in `.ux-profile.md`. Not a finding.
- **Remove the chevron from the rows** (rater 1 item 5): page-patterns has "clickable rows have a resting affordance" as a hard Must line for List / Index, and the spec makes the chevron that affordance (the name is in text colour). Without the chevron a row would have no affordance at rest.
- **Narrow the list column or move the chevron closer at 1280x800 and R1** (rater 2 item 3): the column is `--page-max`, which every screen uses. A narrower Bibliothek would move ⋮ and the title sideways between Bibliothek, Kurs and Einstellungen (P4 consistency), and the Kurs round needs the width for its tiles. Moving the chevron next to the text would leave it floating at different x per row. Left for an issue if the owner wants a narrower list.
- **48 px targets at 1280x800 with a coarse pointer** (rater 2 item 2): the 1280x800 shots use a mouse, where the plan sets 40 px (E5). `--size-target` already switches to 48 px for coarse pointers and pens; the R1 shots (touch) show it at 48 px. No change, per the orchestrator's note.
- **⋮ menu as a bottom sheet on the phone** (rater 2 item 5): the shared Menu is used by the editor and course rounds at the same time; a library-only sheet would break consistency (P4). Leave for an issue.
- **A capture with more courses than fit** (rater 1 item 2): adding a state to `tools/beauty-shots` is outside my paths. With the list under the title, the newest course is always the first row, so where scrolling starts is decided (from the top, newest visible).

## Tests (failing first)

Added to `e2e/tests/library-layout.spec.ts`, run against my own build before the change: 6 failed, 6 passed.

- "nothing moves when the courses arrive" at 412x915, 800x1280 and 1280x800 (`?mock=demo&latency=1500`): the count line's y and height, the list frame's top and each skeleton row's y and height equal the loaded list's. Before: failed on all three sizes (phone: frame and count line moved about 300 px; tablet and desktop: rows 2 and 3 were 1 px off, no dividers).
- "the form sits above the count line, which stays next to its list" at 800x1280 and 1280x800: failed before (the form was inside the list frame, below the count line).
- Phone 412x915 "the list starts under the title, newest first, like the other states": count line at most 40 px under the title, first row in the top 25 %, first row is "Theoretische Informatik", the empty state's message starts within 48 px of the count line. It replaces the old thumb-reach test (list at the foot), which described the layout this loop reverses. Failed before.

All 12 pass after the change.

## Checks

- `pnpm run check`: 0 errors, 0 warnings; licences 24 shipped packages, all allowed.
- `pnpm run lint`: ESLint and Prettier clean (Prettier run with --write on my four files only).
- `pnpm --filter @paigares/ui run test`: 16 files, 116 tests passed.
- `pnpm run i18n:check`: 234 messages, keys match, glossary clean (no message changed by me).
- `node tools/behave-audit/index.mjs`: no count above the baseline.
- Chromium e2e through the shared lock: 145 passed, 0 failed.
- beauty-shots (`--screens library`, own dist): 58 shots, 0 caps hit. I looked at ready and loading at 412x915 (light), create-from-⋮ at 1280x800 (light) and 412x915 (dark): skeleton and list share the frame top, the count line and row dividers; the phone list starts under the title; the form sits above "7 Kurse" on desktop; the phone create-from-⋮ looks like the first start.
