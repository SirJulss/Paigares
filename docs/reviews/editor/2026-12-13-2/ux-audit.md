# ux-audit: editor (fresh round, loop 1)
Build: current tree (the polish round 1 changes included), dist built to the scratchpad, 13 December 2026. 96 shots in loop-1/shots (12 states x 4 sizes x light/dark), 96 in shots-en, metrics.json: 0 caps, no console errors, no metric different from loop 0 (cmp.mjs: no DIFF line). Skills checked: typography, spacing, colour-palette, icon-buttons, keyboard, forms, motion, reduced-motion, empty-states, loaders, viewports, surfaces, page-patterns (canvas exception E2). Exceptions E7 and E8 applied (the slashed zero in "Strg+0" and "0,5 mm", and the bright highlighter dot on dark, are not findings).

Pass
- Controls at rest 6 (412), 10 (800, 1280, R1), 11 with Wiederholen; budget 8 / 12 / 12. Page share 0.93 (412), 0.956 (800), 0.93 (1280), 0.948 (R1); limits 80 / 88 / 90 %. Selection toolbar 5 on compact (pressed Lasso first), 4 elsewhere; pen popover 1 control, eraser popover 0 beyond content choices; limit 6.
- Targets: 48 on every touch size; 40 at 1280x800, which the round captures with a mouse (beauty-shots turns touch off there). The e2e "the bar targets are 48 px at 1280x800 with touch" and the 40 px twin pass. Nothing under 12 px; type sizes per shot at most 3 (12, 14, 16, 20 across the screen), weights 400, 500, 600; no overflow.
- icon-buttons: Ansicht now shows the eye (spec and registry agree), Auf Seite verschieben shows file-input, the selection toolbar and bar buttons carry tooltips with shortcuts; the Lasso is a bar button on medium and expanded and shows the pressed look on the compact ⋮.
- Layout: Stift 1 starts at the same x in short and long course names at 1280 (e2e passes); equal desk on both sides of the page at six widths (e2e passes).
- Selection toolbar on compact sits below a selection in the upper half (editor-selection-412x915) as the spec says.
- behave-audit: no count above the baseline. axe: 48 states, 0 serious or critical. Keyboard probe at 1280: 1 to 4, E, L set the tool and aria-pressed follows; Esc in the pen popover returns focus to Stift 1; G opens the overview and Esc closes it; zoom in from Ansicht returns focus to Ansicht; Wiederholen appears only after Ctrl+Z.

Findings
1. Spec drift (cosmetic): docs/screens/editor.md copy table gives pen_summary as "Fountain pen, Ink", the build shows "Fountain pen, ink" (lower case after the comma, as the Einstellungen test "pen summaries are sentence case" asks). The summary is an accessible description only; no visible effect.
