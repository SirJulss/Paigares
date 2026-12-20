# UX audit: editor (bar with Stift and Textmarker)

Scope: `packages/ui/src/screens/Editor.svelte`, `components/PenEditor.svelte`, `Popover.svelte`; shots in `bar-shots/2026-12-20` (R1, 1280x800, 800x1280, 412x915, light and dark) and `metrics.json`.
Profile: `.ux-profile.md` (draft, unsigned). Canvas exception E2 applies, so page-patterns is `n/a`. Install root: none found in the worktree, so skills were scored from their rules, not from local `SKILL.md` files.
Evidence: screenshots viewed (R1, 800, 412) and metrics for all 8 editor states x 2 themes x 4 sizes; interactive items not run (no browser).

## Hard gate
1 banned list: pass (no blur, gradient, pill; `grep` Editor/PenEditor/Popover).
2 modal vs inline: pass (popover is non-modal, `Popover.svelte`).
3 zero-shift edit: n/a. 4 destructive confirm: n/a (E1: undo covers it).
5 verb-first copy: pass (labels are tool nouns, fine for a toolbar).
6 validation: n/a. 7 motion: unproven (not run).
8 pattern: pass (E2).
9 overflow and targets: pass (overflow 0 in all shots; smallest target 48, 40 on 1280 mouse-only per E5).
10 visual finish: pass with the notes below.

## Findings, ranked
1. DEFECT: the colour/width popover opens only by tapping the tool that is already active. Nothing in the bar signals it (no chevron, no hint). A first-time user sees two icons and no way to change colour. `Editor.svelte` `choose()` line 561; `editor-ready-r1-paigares-light.png`.
2. DEFECT: the width slider's unfilled track is about 2.1:1 against the popover (measured: 178,178,178 on 255 in light; native range, `accent-color` only). Below 3:1 for UI parts. `editor-pen-r1-paigares-light.png`, `PenEditor.svelte:346`.
3. DEFECT: the active tool is marked only by a tint of about 1.2:1 against the bar (light theme). `editor-ready-800x1280-paigares-light.png`.
4. COSMETIC: Stift and Textmarker are two similar 24 px line icons told apart by a small dot; the Textmarker dot is a band only in the code, not visible at rest. `editor-pen-412x915-paigares-light.png`.
5. COSMETIC: the popover has no visible title; the tool is named only for assistive technology (`action_pen_edit`). Settings shows the name on the row. `editor-marker-r1-paigares-dark.png`.
6. COSMETIC: width (0.5 mm, 5 mm) has no stroke preview; the user must write to see what the number means. `editor-pen-412x915-paigares-light.png`.
7. COSMETIC: on R1 and 800 the popover covers the top-left of the page, where the lecture title ink sits. It is non-modal and closes on pen-down, so this is only a look. `editor-pen-r1-paigares-light.png`.
8. COSMETIC: Stiftart is text only here and has icons in Einstellungen; the same editor looks two ways. `editor-pen-r1` vs `settings-pen-r1`.

## Domain skills
colour-palette: pass (swatches show the bright base colour, E8). typography: pass (one size, weights 400/500). spacing: pass. viewports: pass (412 bottom bar, 6 controls). icon-buttons: pass (tooltips and shortcuts in `IconButton.svelte`; names are in the registry). keyboard: unproven. labels: pass (swatches have aria-labels). surfaces: pass (anchored popover). motion, reduced-motion, transitions: unproven. forms, errors, loaders, empty-states, verbs, defaults, page-patterns: n/a.

## Counts
Defects 3, cosmetic 5.
