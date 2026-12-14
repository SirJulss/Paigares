# Settings, polish 1 (after loop 0)

Files changed: `packages/ui/src/screens/Settings.svelte`, `packages/i18n/messages/{de,en}.json` (one key, `language_system`), `docs/screens/settings.md` (anatomy lines for the three changed parts).

## The five changes

1. **Pen dots reach 3:1 in dark** (F4; rater 1 and rater 2, every viewport, dark).
   The dot on each Stift row gets a 1 px ring in `--border-strong` (box-shadow) outside its `--surface` gap border. In Paigares Dunkel the ring is #6b7280 on #1d1f23, about 3.4:1, so the yellow highlighter dot (#494003) of Stift 2 now has a visible outline. The popover swatches in `PenEditor.svelte` already carry a `--border-strong` border, so the shared component stays unchanged.
2. **Stift rows read as editable** (F5; both raters). Each pen row ends in a muted `chevron-right`, the same resting cue the Library and Kurs rows use (`.screen-row .chevron`). `.pen-text` now flexes so the chevron sits at the right edge.
3. **Theme cards stop dominating** (both raters; also helps F1). The outer card frame, the theme-coloured slab and the grey desk tray are gone, and so is the unexplained round accent dot. Each card is now a page sample (paper plus three ink strokes) rendered in its own theme (`data-theme` sits on the paper only), with its label and select on the current surface. The sample of the tone in use carries an accent outline (`--focus-width`, `--focus-offset`). With appearance System, the tone follows `prefers-color-scheme` through a change listener (no timer). Page height at 1280 x 800 drops from 1512 px to 1458 px.
4. **One name for "follow the system"** (F7). `language_system` is now "System" in German and English, the same word as in Darstellung. This also drops the unidiomatic "As the system". The spec's anatomy line is updated.
5. **Heading hierarchy in Schreiben** (F6). The group headings Stifte and Gesten use `--type-h4` (18 px medium) instead of `--type-label`, one step above the field labels (Schreibhand, Mit dem Finger schreiben) and one below the section h2.

## Checked, not changed by me

- **F3, focus after Escape:** `components/Floating.svelte` was changed by a concurrent round while I worked (focus falls back to the trigger when the panel already left the document). I left it alone and checked it: at 1280 x 800, light and dark, Escape after opening Stift 2 by keyboard returns focus to the "Stift 2" row, and after opening Stift 3 by mouse to the "Stift 3" row.

## Skipped, and why

- **F2, loading state blank:** the app shell waits for `prefs.get` before it mounts any screen (`packages/ui/src/main.ts` and `src/lib`, owned by the app-integration workflow). The screen's own `aria-busy` frame never renders, so a skeleton in Settings.svelte would not show. It needs a change in the shell; left for that workflow.
- **Pen editor as a bottom sheet on 412 x 915 and 800 x 1280:** the profile and the spec say the editor opens "the same pen editor as the editor's popover"; a sheet is a new surface pattern for one screen and more than one polish step. Kept for a later loop or the owner.
- **Linux-Stifthelfer visible on the 412 and 800 shots:** the row already hides on Android and non-Linux user agents; the shots run in desktop Linux Chromium, so it shows there. A real platform signal needs the app shell (spec open question 1). Renaming it was not done: the name is fixed in the spec's copy table, and the hint below it already says what it does.
- **Single control type for binary settings:** the switches are on/off gestures; Automatisch/Immer and Automatisch/Aus are modes with a named default, as the spec defines. Not changed.
- **F8 (stutter), F9 (English colour capitalised mid-phrase):** the colour names come from `lib/pens.ts` (`penSummary`), outside my paths, and are also used standalone in the pen editor. Left open.

## What I ran

- `pnpm --filter @paigares/ui run check`: 0 errors, 0 warnings, licences allowed. (Root `pnpm run check` fails in `packages/api/src/tauri.test.ts`, a concurrent app-integration change, not mine.)
- `pnpm run lint` (ESLint and Prettier): clean.
- `pnpm --filter @paigares/ui test`: 11 files, 74 tests passed.
- `pnpm run i18n:check`: 218 messages, keys and glossary clean.
- `playwright test --project=chromium` (`pnpm run e2e -- --project=chromium` passes the flag after `--`, so WebKit also starts and fails for lack of a browser): 12 passed, 2 failed. `library.spec.ts` "puts the actions in the bottom 40 %" fails on the Library screen (another round's area). `flows.spec.ts` "with the keyboard alone" passed when run alone (it failed once while other builds ran). No test touches Settings.
- Own build and probe (`work/p1.mjs`): axe (WCAG 2.2 AA tags) finds nothing at 412 x 915 and 1280 x 800, light and dark; the active sample matches the tone; the dot ring computes. Screenshots: `/tmp/claude-0/s/148651424614/scratchpad/rounds/settings/polish-1-shots/`.
