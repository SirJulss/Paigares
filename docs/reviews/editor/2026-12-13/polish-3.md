# Editor, polish 3 (after loop 2)

Every check used one build: a `vite build` of the current working tree, written to
`/tmp/claude-0/s/148651424614/scratchpad/rounds/editor/polish3-dist` and served by `vite preview --bypass-lock` on port 4323 with `?mock=demo`. The probe script (`p3.mjs`) and the screenshots are in `/tmp/claude-0/s/148651424614/scratchpad/rounds/editor/polish3/`.

I made three changes. The other suggestions contradict the plan, the spec or `.ux-profile.md`, or they live outside this round's paths. Each one is listed below with its reason, so the orchestrator can send it to the right workflow.

## Changes

1. **"Mit dem Finger schreiben" in ⋮ gets its hand icon and a visible checkbox state (both raters; spec ⋮ menu).**
   Finding: in `Menu.svelte`, a checkbox item replaced its icon with a check mark that was hidden while off. The item therefore had no icon and no visible state when off, and it looked like a plain command.
   Change (shared component, but the finding is about the component itself; the editor's ⋮ is the only caller that passes `checked`): the lead slot always shows the action's registry icon, `hand` here. The state is a box at the trailing edge. Off, it is empty with a 1 px `--border-strong` edge. On, it fills with `--accent` and shows a `--text-on-accent` check. Only tokens are used (`--size-icon-menu`, `--radius-paper`). The role stays `menuitemcheckbox` with `aria-checked`. The spec's ⋮ line now describes this.
   Checked: at 1280x800 and 412x915, light and dark, the probe finds role `menuitemcheckbox`, `aria-checked` false, a lead icon and a 20 px box. After a tap and reopening the menu, `aria-checked` is true. Screenshots: `crop-off-dark.png` (empty box) and `crop-on-412-light.png` (filled box). axe finds nothing with the menu open.

2. **Popovers, menus and the page overview sit inside the `main` landmark (accessibility-review: axe region, moderate).**
   Finding: `Editor.svelte` rendered its Menu, Popover and PageOverview blocks after `</main>`, so an open `.floating` sat outside every landmark.
   Change: those blocks moved inside `<main>`. They are `position: fixed`, so the layout and the grid do not change. No other screen is affected.
   Checked: the open ⋮, the open Ansicht and the open pen popover at 1280x800, and the open ⋮ at 412x915, in light and dark: the probe finds the menu inside `main`, and axe reports no violations at all, moderate ones included. The popover position did not change (x 238, y 51.5 at 1280x800).

3. **The error state has a named level-one heading (accessibility-review: axe empty-heading, minor).**
   Finding: when neither the lecture nor its course opens (the `editor-error` state uses a bogus course and a bogus lecture), the hidden h1 `#editor-title` was empty.
   Change: a new message `editor_title_fallback` ("Vorlesung" / "Lecture") is the h1 when neither a lecture number nor a course title is known. I added a row for it to the spec's copy table.
   Checked: in the error state at 1280x800 and 412x915, light and dark, the h1 reads "Vorlesung" and axe reports nothing. `pnpm run i18n:check`: 226 messages in de and en, keys and inputs match, glossary clean. `@paigares/i18n` had to be recompiled (`pnpm --filter @paigares/i18n build`) before Vite picked up the new key. Without that step the editor crashed with "(void 0) is not a function".

## Suggestions not taken, and why

- **Lasso glyph (reads as a speech bubble), Ansicht's eye icon, and a different icon for "Vorlesung in den Papierkorb" (both raters, all three loops).** The screenshots confirm both raters: Lucide `lasso` does look like a speech bubble. Each icon belongs to the action's registry definition (`packages/ui/src/actions/registry.ts`, sprite list `actions/icons.ts`), and this round may change `actions/**` for placement only. Overriding an icon inside the screen would get around the registry. Suggested registry change for whoever owns it: `tool.lasso` gets `lasso-select`, `view.menu` gets `scan-search` (zoom icons are taken by the zoom actions), and `lecture.trash` gets `book-x` or `folder-x`. Each new icon has to be added to `icons.ts` and the sprite, and the spec's registry table has to change with it. These are the most-repeated findings, so they are probably worth more than anything I could change here.
- **Fold Ansicht into ⋮ until Test 3 (both raters).** This contradicts the plan's decision of 13.12.2026 and the spec's Ansicht menu (open question 1). It stays with the owner.
- **48 px bar buttons at 1280x800 (rater 1).** `.ux-profile.md` sets 48 dp on coarse pointers and 40 px when the only pointer is a mouse. The 1280x800 shot is a mouse viewport, and R1 (coarse) already gets 48. Enlarging would go against the profile.
- **Centre the page with equal gutters, and cap the fit width on R1 (both raters, ui-review, ux-audit).** The ink engine places the page: `fitWidth()` in `packages/ink/src/engine.ts` uses `FIT_MARGIN_PX` for the zoom but leaves the view's x at 0, which puts the page flush left. The fix belongs in the engine or its mount options (render and app-integration workflows). A CSS padding on the host would only shrink the host and keep the asymmetry.
- **Lighter dark highlighter ink and Marker dot (both raters, ui-review).** `--hl-yellow` (#494003 in the dark themes) is a generated theme token (`packages/design`, `cargo xtask themes`). The contrast gate darkens dark bands on purpose so that every ink keeps 4.5:1 on them. Making the band lighter needs a gate decision in the theme pipeline, not a component change. The dot's `--text-muted` ring from polish 2 still gives it a boundary of at least 3:1.
- **Course name on ‹ in the error state at 1280x800 and R1 (rater 1).** The `editor-error` state opens a course that does not exist, so there is no name to show. With a real course and an unknown lecture, the name already shows (polish 1).
- **Capture the toasts status.error and status.warning and the page.loading state on all viewports (rater 1, the Robustheit cap).** This is a change to the state list in `tools/beauty-shots/states.mjs`, which is outside this round's paths. The UI for both toasts exists (`enqueue` and `showInTrash` in `Editor.svelte`). Reaching them needs a MockBackend fault switch (`packages/api`, app-integration).
- **Pen colour and pen type changes fail in `?mock=demo` (walkthrough, criterion 3).** Unchanged: the cause is MockBackend `prefs.set` (`packages/api`, app-integration). `finger_mode` saves fine through the same call, so the failure is specific to the `pens` value.

## Commands

- `pnpm run check`: all packages done. ui svelte-check: 205 files, 0 errors, 0 warnings. Licences: 24 shipped packages, all allowed.
- `pnpm run lint`: ESLint clean, and Prettier reports every file formatted. I ran Prettier only on `Editor.svelte` and `Menu.svelte`.
- `pnpm --filter @paigares/ui test`: 11 files, 73 of 73 passed.
- `pnpm run i18n:check`: 226 messages, glossary clean.
- `node tools/behave-audit/index.mjs`: rawPxLength 0, no count above the baseline.
- e2e, Chromium: 14 of 14 passed with the e2e package's own config (`PLAYWRIGHT_CHROMIUM_EXECUTABLE=/opt/pw-browsers/chromium npx playwright test --project=chromium` in `e2e/`), and 14 of 14 passed against this round's build on port 4323. The literal `pnpm run e2e -- --project=chromium` passes `--` through to Playwright. The project filter is then lost, the run also starts WebKit, and without the environment variable it looks for a headless shell that is not installed, so all 28 tests failed at browser launch, before running.
