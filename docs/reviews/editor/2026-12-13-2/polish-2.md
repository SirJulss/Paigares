# Editor, fresh round, polish after loop 1

Note: the orchestrator's WIP commit b0e3b39 landed while this pass ran, so part of the changes below (icons, registry, IconButton, long-press, position, toast getter, e2e spec) are already in that commit; the rest is in the working tree.

## Report finding (not cosmetic: none; cosmetic: one)

1. **Spec drift, pen_summary** (ux-audit and copy-check, cosmetic). `docs/screens/editor.md` copy table now says "Fountain pen, ink" (sentence case, as built and as the Einstellungen test asks). Spec only.

## Raters' changes made

2. **Names on touch: long press shows the tooltip** (rater 1 on Auf Seite verschieben…, the pressed Lasso on compact and the Lasso in the bar; rater 2 "pen or finger users get no tooltip"). New pure helper `packages/ui/src/lib/long-press.ts`: a touch held 500 ms shows the control's tooltip, the lift does not run the action, a shorter tap runs at once with no delay; pen and mouse never start it (they hover); nothing shows while the pen is down on the page (new read-only getter `toasts.penDown` in `packages/ui/src/lib/toast.svelte.ts`, which already tracks it for P5); the timer runs only while a finger is on the control (budget row 12). Wired into `packages/ui/src/components/IconButton.svelte` (pointer handlers, swallowed click after a long press, no touch context menu, `-webkit-touch-callout: none`), so every icon control on every screen gets it; behaviour of taps and mouse is unchanged. In the editor the pressed Lasso of the compact selection toolbar now has a tooltip (it had `tooltip="none"`), and the selection toolbar's tooltips go above on compact. Tests first: `long-press.test.ts` (6 cases, failed with no module), e2e "a long press shows the name of ⋮ and the lift does not open it" (412x915, touch).
3. **Selection toolbar docks above the bottom bar on compact** (rater 2; rater 1 noted the same y ≈ 205). New pure `dockAboveBar` in `packages/ui/src/lib/position.ts`; `Editor.svelte` docks the bar 8 px above the bottom bar, keeps the x on the free-hand edge of the selection, and falls back to the thumb-side rule (above the selection) when the docked bar would cover the selection. Still at most 5 controls; medium and expanded unchanged (above the selection, away from the writing hand). Tests first: two cases in `position.test.ts` (failed: no function); e2e "the selection toolbar docks just above the bottom bar".
4. **Ansicht icon eye -> `panels-top-left`** (rater 2; rater 1 wanted it folded into ⋮, see skipped). A Lucide page-layout icon; the eye read as show/hide or preview. `registry.ts`, `icons.ts` (adds `panels-top-left`, drops the unused `eye`). Test first: `registry.test.ts` updated, failed before.
5. **Course name beside ‹ on medium** (rater 1, 800x1280; plan tablet bar "[‹ ThI]"). `Editor.svelte` renders the named Zurück on medium and expanded with the same fixed width; on medium it may shrink (down to a 48 px target) only when the window is too narrow for the whole bar, never because of a longer name. No change to the control count (budget 10/11 of 12). Tests first: e2e "Stift 1 starts at the same x in a short and a long course name at 800x1280" (failed on the base: no named back on medium) and "the bar does not overflow at the narrowest medium width with touch" (600x960).
6. **Pen popover: no grey "Tinte" beside Farbe** (rater 2; copy-check noted Tinte is the default colour's name). `PenEditor.svelte` drops the colour name from the legend; the chosen swatch shows the colour and its radio keeps the name as accessible label. This shared component also shows in Einstellungen; the finding is about the component itself, and Einstellungen' pen row still says "Füller, Tinte".
7. **Eraser heading "Radiert" -> "Radierart" / "Erases" -> "Eraser type"** (rater 2: read as a past participle). `packages/i18n/messages/{de,en}.json`, parallel to Stiftart. Test first: e2e "the pen and eraser popovers head their choices plainly" (failed on "FarbeTinte").
8. **Spec** `docs/screens/editor.md`: anatomy (course name on medium too), pen popover (no colour name), eraser popover (Radierart), selection toolbar (compact docking), new line "Names on touch", copy table (pen_summary, eraser_mode, editor_back_named), registry icon of `view.menu`.

## Skipped, with reasons

- **Fold Ansicht into ⋮** (rater 1): the plan keeps Ansicht as its own control on medium and expanded (it will hold Handschrift, Beides, Reinschrift; in Test 1 zoom and the page overview). The icon was changed instead (item 4).
- **Plainer lasso glyph** (rater 1, offered as an alternative to long press): the plain Lucide `lasso` read as a speech bubble in the first round of 13 December 2026, which is why `lasso-select` is used; the long-press name (item 2) is the other option the rater named.
- **New icon for Auf Seite verschieben…** (rater 1): kept `file-input` (an arrow into a page). The Lucide alternatives say something else (`file-symlink` a link, `file-output` export, `file-up` upload); the long-press name (item 2) gives touch users the label the rater asked for.
- **Brighter Marker on dark paper and no slashed zero in "0,5 mm" and "Strg+0"** (both raters): owner decisions E8 and E7 in `.ux-profile.md`; not findings.
- **Lasso into the compact bar** (rater 2): the plan fixes the compact bar (‹ or Fertig, Stift 1, Stift 2, Radierer, Rückgängig, (Wiederholen), ⋮) and keeps Lasso in ⋮.
- **Shots of status.error, status.warning, page.loading and 1280x800 with a coarse pointer** (rater 2): capture scenarios of `tools/beauty-shots`, outside my paths. The 48 px targets with touch at 1280x800 are proven by `e2e/tests/editor-polish.spec.ts` (48 px with `hasTouch`, 40 px without); the orchestrator may take the 1280x800 and r1 shots with touch.

## Checks

- `pnpm run check`: 0 errors, 0 warnings; licences: 24 shipped packages, all allowed.
- `pnpm run lint`: ESLint clean, Prettier "All matched files use Prettier code style!".
- `@paigares/ui` Vitest: 16 files, 116 tests passed.
- `pnpm run i18n:check`: 232 messages, keys and inputs match, glossary clean.
- `node tools/behave-audit/index.mjs`: no count above the baseline.
- Chromium e2e through the lock: 127 passed, 13 failed, none of them editor tests (all 25 editor tests pass, including the 6 new ones). The failures are the course round's uncommitted test-first spec `e2e/tests/course-polish-2.spec.ts` (12) and `library-layout.spec.ts:85` "Test not found in the worker process" (the library round edited that spec during the run). Log: /tmp/claude-0/s/148651424614/scratchpad/fresh/editor/e2e-polish-2.log
