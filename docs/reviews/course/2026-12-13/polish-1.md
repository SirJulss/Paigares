# Course, polish 1 (after loop 0)

Five changes, chosen for effect per effort from both raters and the report findings. Semantic tokens only; no new controls; the spec is updated where the behaviour changed.

## Changes

1. **Error state offers one way out** (both raters; ux-audit "actions for a course that cannot be opened"). When `course.get` fails, the header hides ‹, Mitschreiben (header and the compact foot bar) and ⋮. The card's Zurück is the one way back (the spec's `page.error` row names it; the errors rule wants recovery inside the message). Alt+← still works. Files: `packages/ui/src/screens/Course.svelte`, `docs/screens/course.md`.
2. **Undo toast at the bottom on compact widths** (both raters; ui-review "toast overlays the second H1 line at 412"). `ToastHost` now puts the toast above the bottom bar below 600 px wide or 480 px high, whatever position the host passes. This is what `ux-design-system.md` (Toast: "compact: above the bottom bar; m/e: top centre") already says; App.svelte passed `top` everywhere but the editor. App.svelte is outside my paths, so the rule sits in the component's CSS. Other screens get the same compact behaviour (the editor already had it). File: `packages/ui/src/components/ToastHost.svelte`.
3. **Rename field wraps like the H1, and the hint fits the input** (both raters; ux-audit "rename field clips 'Theoretische Informatil'"). The field is a one-row textarea that fills the H1's box. While renaming, the hidden H1 holds the draft and sizes the box, so a long name wraps to two lines with no layout shift at the start. Enter still saves (no line breaks; pasted breaks become spaces), Esc cancels, `enterkeyhint="done"`. The hint reads "Enter speichert, Esc bricht ab." only with hover and a fine pointer; on touch and pen it reads "Tippe daneben, um zu speichern." / "Tap outside to save." (new key `course_rename_hint_touch`, de and en). Files: `Course.svelte`, `packages/i18n/messages/{de,en}.json`, `docs/screens/course.md`.
4. **Meta line on the H1's left edge, with a gap under a two-line title** (rater 2; rater 1's alignment item). `.meta` is indented by `(--size-target + --size-icon) / 2 + --space-8`, the H1's start after ‹ and the header gap, and gets `--space-4` above it. Checked: at 1280x800 the meta starts at x=292, like the H1. Rows keep their frame padding: aligning the row text too would need the back control out of the page margin, which `base.css` puts there on purpose for every list and detail screen. File: `Course.svelte`, spec anatomy line.
5. **Loading skeleton for the header** (rater 2; rater 1's Robustheit cap; spec `page.loading`: "Header skeleton and three skeleton rows"). After 100 ms the title box shows a static title block and the meta line a short block, above the existing three skeleton rows. File: `Course.svelte`.

## Skipped, and why

- **Visible save and cancel buttons for touch** (rater 1): two new controls with no registry action and no place in the spec's control budget. Change 3 gives touch a correct hint instead. Tapping outside saves, and Ctrl+Z or the menu undoes a rename.
- **Moving the toast off the header at medium and expanded** (rater 1): `ux-design-system.md` fixes "m/e: top centre" for toasts. A change there belongs to the design system, not this screen. It is also a shared App.svelte decision, outside my paths. The owner or the library round should decide.
- **Paper popover Muster as a 2x2 grid** (rater 1): `Segmented` is shared and the finding is about this screen's layout. Left for the next loop.
- **Capturing `course-loading` and `field.invalid`** (both raters): `tools/beauty-shots/states.mjs` has no `course-loading` state (it has `library-loading` and `trash-loading`). It needs a `{ screen: 'course', name: 'course-loading', query: '?mock=demo&latency=1500' }` entry that opens the course during the latency. The tools are outside my paths. I captured it by hand (below).
- **Rückgängig on the trash toast not restoring the library row** (ux-audit, AC5), **Ctrl+Z ignored in the paper popover** (AC4), **English dates day-first**: these live in `packages/ui/src/lib` (undo, keyboard, `formatDate`), which belongs to the app-integration workflow.
- **Compact tab order** (AC6), **empty-state Mitschreiben duplicated in the frame at m/e**, **empty-state copy**: cheap and still open, but they fall outside the five.
- **Monospace dates** (ux-audit, anti-slop): the row dates use `--type-secondary` with `tabular-nums` in Atkinson Hyperlegible Next. Its slashed zero looks like a monospace face, but it is not one. No change.

## Checked

- `pnpm --filter @paigares/ui check`: 0 errors, 0 warnings (after `pnpm --filter @paigares/i18n build` compiled the new key). `pnpm run check` fails only in `packages/api` (`src/tauri.test.ts` ErrorCode type), which this round did not touch.
- `pnpm run lint`: ESLint and Prettier clean.
- `pnpm --filter @paigares/ui test`: 11 files, 74 tests passed.
- `pnpm run i18n:check`: 218 messages, keys match, glossary clean.
- e2e chromium (`pnpm exec playwright test --project=chromium` in `e2e/`): 13 passed, 1 failed. The failure is `library.spec.ts:136`: "Kurs anlegen" sits at y=217 on 360x800, not in the bottom 40 %. That is the library screen, which another round is changing. No course code is involved. Note: `pnpm run e2e -- --project=chromium` passes the `--` through literally and also runs WebKit, which is not installed.
- beauty-shots for course (48 shots, 0 caps): `/tmp/claude-0/s/148651424614/scratchpad/rounds/course/polish-1/shots/`. Looked at: rename at 412x915 (name wraps to two lines, touch hint, meta aligned), error at 412x915 (card only), ready at 1280x800 (meta at the H1's edge).
- Loading by hand (`latency=1500`): `/tmp/claude-0/s/148651424614/scratchpad/rounds/course/polish-1/loading-412.png`, `loading-1280.png`.
- Toast after "Kurs in den Papierkorb" at 412x915: bottom of the screen, library header free: `/tmp/claude-0/s/148651424614/scratchpad/rounds/course/polish-1/toast-412.png` (1280: `toast-1280.png`, still top centre as the design system says).
