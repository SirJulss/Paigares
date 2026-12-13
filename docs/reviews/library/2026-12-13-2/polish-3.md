# Bibliothek, fresh round, polish 3 (after loop 2)

The report had no findings, so this loop only makes rater changes.

## Changes

1. **One top offset for the create form on both paths** (rater 1 item 2; 800x1280, 1280x800, R1).
   - `packages/ui/src/screens/Library.svelte`: the extra `margin-top: 16px` on the ⋮ form frame (`.creating`) is gone. Both paths now use the frame's 8 px under the header: the form's frame sits at y = 64 and the field at the same y. Before this change the ⋮ form was at 72 and the first-start form at 64. On the phone both were already at 64.
2. **Phone, Kurs anlegen from ⋮: the list stays visible under the field, and Kurs anlegen stays pinned at the foot** (rater 1 item 3, rater 2 item 5).
   - On screens narrower than 600 px the form's two blocks (`.fields` and `.buttons`) join the page's flex column through `display: contents` on the section, the row and the form. The order is title, field card, "7 Kurse", list, then the buttons. The buttons sit last, `position: sticky; bottom: 0` on `--bg`, with the page's bottom padding (safe area included). Kurs anlegen and Abbrechen therefore sit at the foot in the same place as at the first start, and the rows scroll under them. At the end of the scroll the last row clears the buttons. The DOM order is unchanged: field, Kurs anlegen, Abbrechen, rows. Tab therefore goes from the field to the form's own actions first, as before. The 412x915 shot shows all 7 rows between the field and the buttons.
3. **Empty and error messages on the phone have no card frame** (rater 1 item 5).
   - Below 600 px `.anchored .copy` loses its border, background, radius and shadow. It keeps a 16 px block padding and lines up with the title "Kurse", the page's text edge. Inside a frame the 16 px inset matches the rows. On a bare page it would leave the text floating 33 px from the edge under a title at 16 px. The field in create mode keeps its card, because it sits above other content (the buttons, and the list from ⋮).
4. **Empty-state text checked against home-server sync** (rater 1 item 4, rater 2 item 4).
   - "Die Notizen bleiben auf diesem Gerät." / "Your notes stay on this device." would become false once Test 2 syncs to the home server. The text is now "Deine Notizen werden auf diesem Gerät gespeichert." / "Your notes are saved on this device.", which stays true with sync, follows the "du" rule and keeps the "what is safe" role. I left the error text "Deine Notizen sind auf diesem Gerät sicher." unchanged, because it stays true. Files: `packages/i18n/messages/{de,en}.json` (values only, same key) and the wording in `packages/ui/README.md`.
5. **Spec** `docs/screens/library.md`: the shared top offset, the phone create from ⋮ (the list between the field and the pinned buttons), the frameless phone messages lined up with the title (Inset and Narrow line), and the new copy row with its reason.

## Skipped, and why

- **Remove the count line "7 Kurse"** (rater 1 item 1, rater 2 item 1): the plan's screen table (docs/plan.md, line 349: "Liste, Zählzeile, Blättern erst ab 50 Zeilen") and the owner's exception E3 in `.ux-profile.md` require a count line below 50 rows. The orchestrator's note says the same ("it stays a list with its count line"). Rater 1's alternative, showing it only above 50 rows, inverts E3.
- **Drop the list frame's border or its row dividers** (rater 2 item 2): the spec's anatomy is the L1 list frame with hairlines, and `.screen-frame` with dividers is the shared list surface of the Papierkorb and Kurs screens. A frameless or divider-less list only in the Bibliothek would break P4 consistency while those rounds run. This can go into an issue for a change across all screens.
- **Cap the list width at 800x1280 or move the chevron next to the text** (rater 2 item 3): the column is `--page-max`, which every screen uses. A narrower Bibliothek would move the title and ⋮ sideways between Bibliothek, Kurs and Einstellungen (P4), and the Kurs round needs the width for its tiles. A chevron next to the text would sit at a different x in each row, which costs the list its one aligned resting affordance (page-patterns, List). Same reason as in polish 2. This can go into an issue if the owner wants a narrower list column on all screens.

## Tests (failing first)

I built the code before my change into a scratch folder (`p3/dist0`) and ran the library specs against it on a private port. 5 failed and 21 passed:

- `e2e/tests/library-layout.spec.ts` "the create form has one layout at the first start and from ⋮" now also compares the field's y on both paths. It failed at 800x1280 and 1280x800 (8 px off).
- New, phone 412x915: "creating from ⋮ keeps the list under the field and Kurs anlegen at the foot". The count line is under the field, the first row is visible in the top 60 %, and Kurs anlegen is in the bottom 25 % and inside the viewport, also after scrolling 300 px. It failed (the list was hidden).
- New, phone: "the empty and error messages have no card frame" (border 0, transparent background, no shadow). It failed.
- `e2e/tests/library.spec.ts`: the expected empty-state body in German and English follows the new copy. It failed on the old build.
- "rows, messages and the form share one text inset" now expects the phone's empty and error headings at the title's x, and the wider sizes unchanged.

After the change all 26 library specs pass against my build.

## Checks

- `pnpm run check`: 0 errors, 0 warnings; licences: 24 shipped packages, all allowed.
- `pnpm run lint`: ESLint clean. Prettier reports one file, `packages/ui/src/components/Menu.svelte`, which another round is editing. I did not touch it. My seven files pass `prettier --check`.
- `pnpm --filter @paigares/ui run test`: 16 files, 116 tests passed.
- `pnpm run i18n:check`: 236 messages, keys and inputs match, glossary clean.
- `node tools/behave-audit/index.mjs`: no count above the baseline.
- Chromium e2e through the shared lock: 149 passed, 1 failed. The failure is `tests/editor.spec.ts:24`, "opening a lecture records the reading position…". It expects the indicator text "Seite 1 von 1" but finds "Vorlesung 1, Seite 1 von 1". That is the editor round's ongoing change to its page indicator, not this screen, and I did not touch it. All library, flows and layout tests pass.
- beauty-shots (`--screens library`, own dist in `p3/dist3`): 58 shots, 0 caps hit. I looked at create-from-⋮ 412x915 light (field card, "7 Kurse", 7 rows, pinned Kurs anlegen and Abbrechen), empty 412x915 light and dark, error 412x915 light (frameless, lined up with the title) and create-from-⋮ 1280x800 dark (form at the first-start offset, above the count line).
