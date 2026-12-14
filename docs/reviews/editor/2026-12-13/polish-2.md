# Editor, polish 2 (after loop 1)

Build used for every check: `vite build` of the current working tree to
`/tmp/claude-0/s/148651424614/scratchpad/rounds/editor/polish2-dist`, served by `vite preview` on port 4322 with `?mock=demo`. Probe scripts and screenshots are in `/tmp/claude-0/s/148651424614/scratchpad/rounds/editor/polish2/`.

## Changes

1. **No raw 2px in the ink-dot ring (both raters, ux-audit; the Praktikabilität cap).**
   Finding: `Editor.svelte` drew the ring as `box-shadow: 0 0 0 1px var(--bg), 0 0 0 2px var(--border-strong)`, and the behave-audit counted it as one rawPxLength hit with none allowed.
   Change: the gap stays a 1 px hairline shadow in `--bg`. The ring is now `outline: 1px solid var(--border-strong); outline-offset: 1px`, which draws the same 1 px ring just outside the gap using only hairlines. Its size and position are unchanged.
   Checked: `node tools/behave-audit/index.mjs` gives rawPxLength 0 and "No count rose above the baseline". The light crop `polish2/dots-light.png` matches loop 1.

2. **The Marker dot reads in dark (both raters, ui-review).**
   Finding: in paigares-dark the Stift 2 dot (`--hl-yellow` #494003) still blended into the bar, because the `--border-strong` ring (#6b7280) is too weak against both the bar and the olive.
   Change: a dot whose colour is a highlighter colour gets the class `band`, and its ring takes `--text-muted` (dark #b4b9c1, light #5f6470). Ink dots keep `--border-strong`. The dot still shows the real highlighter colour, so it matches the swatches in the pen popover and the ink on the page.
   Checked: `polish2/dots-dark.png` shows the olive dot inside a clear light ring. Probe: the computed outline in dark is rgb(180,185,193).
   Not done: lifting the dark highlighter ink on the page. It comes from the generated theme tokens (`packages/design`, theme pipeline), which are outside this round's paths.

3. **Main landmark, level-one heading and a correct toolbar name (accessibility-review).**
   Finding: axe (moderate) reported landmark-one-main, page-has-heading-one and region. The top bar was also named "Seiten von Vorlesung 8", the same name as the page stack.
   Change: the editor root is now `<main aria-labelledby="editor-title">` with a visually hidden `<h1>` "Vorlesung 8" (the existing `section_lecture`; the course name if the lecture did not open). The bar is named by the new message `editor_tools_label`, "Werkzeuge" / "Tools". Layout is unchanged (same class, same grid).
   Checked: at 1280x800 and 412x915, in light and dark, the probe finds 1 main, h1 "Vorlesung 8" and the bar "Werkzeuge". axe on the ready state and with the Seitenübersicht open reports no violations at all, the moderate ones included.

4. **The blank trailing page is marked as one (rater 2, copy-check).**
   Finding: "Neue Seite" named the empty page after the last one, in the indicator and in the Seitenübersicht. It sat next to "Seite 1" while the course said "1 Seite", and it could read like an add action.
   Change: the message `editor_new_page` becomes `editor_blank_page`, "Leere Seite" / "Blank page". In `PageOverview.svelte` that tile (number 0) gets a dashed `--border-strong` paper edge and a `--text-muted` caption, so it reads as not yet there. Numbered pages are unchanged, and the overview is used only by the editor. The spec's anatomy and copy table are updated.
   Checked: the overview labels are ["Seite 1", "Leere Seite"]. `polish2/pages-1280-dark.png` shows the dashed ghost tile. axe reports nothing on the open sheet.
   Not done: the ghost on the canvas itself. The engine draws the pages (render workflow).

5. **English page stack name (copy-check).**
   Finding: "Pages of lecture 8" reads awkwardly.
   Change: `editor_pages_label` en is now "Lecture {number} pages". German stays "Seiten von Vorlesung {number}".
   Checked: `pnpm run i18n:check` reports 222 messages in both languages, keys and inputs match, and the glossary is clean.

## Suggestions not taken, and why

- **Fold Ansicht into ⋮ on medium and expanded (both raters).** This contradicts the plan's decision of 13.12.2026 ("Oberfläche von Test 1": zoom stays in Ansicht, not ⋮) and the spec's Ansicht menu. It is left for the owner (spec open question 1).
- **Swap the eye icon of Ansicht and the Lasso glyph (both raters).** An icon is part of the action's registry definition. This round may change `packages/ui/src/actions/**` for placement only. Suggested alternatives: `zoom-in` or `scan-search` for Ansicht, and `lasso-select` for Lasso, each to be added to `actions/icons.ts`.
- **Retry button in the error state, and a course-named back on all widths (rater 1).** The spec's `page.error` row (changed in polish 1 after both raters asked for it) keeps one way out, Zurück. A retry would re-run the editor's mount and engine setup, which belong to the app-integration workflow, and the state's usual cause (an unknown or trashed lecture) does not go away on retry. On compact and medium, Zurück is icon-only by the spec's anatomy. Expanded already shows the course name when the course loads.
- **Centre the page and cap the fit width at 1280x800 and R1 (both raters, ui-review).** The probe shows the engine placing its page canvases at x=2 with a width of 1248 inside a 1280 px host. Page position and `fitWidth` belong to the ink engine and its mount options (render and app-integration workflows).
- **Pen colour and type changes fail in `?mock=demo` (walkthrough, criterion 3).** The cause is in MockBackend `prefs.set` (`packages/api`, app-integration). It still has to be fixed there.
- **Lighten the dark highlighter ink on the page.** This is a generated theme token (see change 2).

## Commands

- `pnpm run check`: all packages done; ui svelte-check 0 errors and 0 warnings; licences: 24 shipped packages, all allowed.
- `pnpm run lint`: ESLint clean; Prettier: all matched files use Prettier code style.
- `pnpm --filter @paigares/ui test`: 11 files, 74 of 74 passed.
- `pnpm run i18n:check`: 222 messages, glossary clean (new keys `editor_blank_page` and `editor_tools_label`; `editor_new_page` removed and no longer used anywhere).
- `node tools/behave-audit/index.mjs`: rawPxLength 0, no count above the baseline.
- e2e, Chromium: 14 of 14 passed against this round's own build (port 4322). `pnpm run e2e -- --project=chromium` passes the literal `--` through to Playwright, so the project filter is lost. That run also started WebKit, which is not installed, and its own web server could not start because another workflow holds port 4173. Its Chromium tests passed against that server.
