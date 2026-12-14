# ux-audit: Einstellungen, loop 1 of the fresh round (13 December 2026)

Pattern: Settings (page-patterns, pattern 5), one column, stacked sections, instant save. Shots: loop-1/shots (de), loop-1/shots-en. Checked against typography, spacing, colour-palette, icon-buttons, keyboard, forms, motion, viewports, empty-states, loaders, errors, labels, verbs.

## Passes
- typography: four sizes (14, 16, 20, 26), three weights (400, 500, 600) on every ready shot; 3 or fewer on pen shots, 2 on error shots. Same as loop 0.
- spacing: section rhythm is regular; Stifte and Gesten both sit 8 px under their group label (polish 1, item 6).
- viewports: no overflow at 412x915, 800x1280, 1280x800, R1; one column capped at the page width on wide screens.
- keyboard: Tab order is reading order (Zurück, appearance, theme fields, language, four pen rows, switches, hand, finger); focus returns to the pen row after Escape; each radio group is one native Tab stop.
- forms: every control has a visible label (field label or fieldset legend); no placeholders; instant save, no submit button.
- loaders: header at once, skeleton after 100 ms, shaped like the sections. The earlier blank page is gone (shot settings-loading-*).
- icon-buttons, verbs: one registry action at rest (nav.back, icon plus tooltip and shortcut); the error state's button is "Erneut versuchen".
- colour-palette: semantic tokens only; behave audit all counts 0.

## Findings
1. Pen target size on R1 (not cosmetic). With a pen or mouse on a desktop the browser reports a fine pointer, so the segmented controls, theme selects and Zurück are 40 px tall (smallest target 40 at 1280x800, light and dark). The skill's cap table asks 48 dp for pen and 40 px for mouse only; the product's main device R1 is pen first. The size comes from the shared design tokens, not from this screen's CSS; the metric is measured with a mouse, so no cap applies, but a pen user on R1 gets 40 px. Touch contexts measure 48 px.
2. The spec's behave row `status.error` (save failed, message under the control) has no shot, so its look is unverified (cosmetic, a coverage gap of the shots tool, `tools/beauty-shots/states.mjs` has no settings save-error state).

No other defect against the skills.
