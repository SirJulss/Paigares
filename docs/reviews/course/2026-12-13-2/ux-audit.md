# ux-audit: Kurs, fresh round, loop 1 (uncalibrated)

Evidence: shots in loop-1/shots (88, German) and loop-1/shots-en (88), metrics.json, axe.txt, behave-audit (no count above baseline), chromium e2e 123 of 123. Profile exceptions E1 to E8 applied (E7 slashed zero is not a finding; E8 not relevant here, only the highlighter band in thumbnails, which is a dark tone on dark paper as specified).

Pattern: Detail (page-patterns), named in the spec. Pass.
- typography: sizes 14, 16, 26 (3 of 5 allowed); weights 400, 500, 600; 2 sizes in the header. Error state now 14, 16, 26, was 16, 26 (spec changed on purpose, item 8 of polish-1). Pass.
- spacing: one left edge for H1, meta line, caption, sheets and labels at 412, 800, 1280. One sheet size across newest row and tiles (AC2 test passes at 360 to 1920). Pass.
- colour-palette: only Mitschreiben uses the accent; sheets are paper with paper-edge, no shadow; dark theme shows the dark opaque highlighter band. Pass.
- icon-buttons: three controls at rest (nav.back, lecture.start, more.open), icon plus label for Mitschreiben, icon-only back and more with names. Pass.
- viewports: no overflow at 412, 800, 1280, R1 (metrics overflow 0 in all 88 shots); smallest target 48 with touch, 40 mouse-only (E5). Mitschreiben at the foot in thumb reach on compact. Pass.
- keyboard: one roving tab stop for the grid, arrows, Home, End, Enter (e2e AC6). Focus returns to the opener after the editor (walk: "Seite 2 von Vorlesung 8"). Pass.
- loaders / empty-states: loading is a static skeleton with hidden, non-focusable controls; empty state names the next action; error state says what failed, that notes are safe, one way out. Pass.
- motion / reduced-motion: no animation on the screen; idle test shows zero timers after paint. Pass.
- surfaces: rename inline, paper as popover (above the foot bar on compact), trash reversible with undo, no dialog (E1). Pass.
- verbs / labels / errors: buttons name the action; error copy does not blame. Pass.

Findings: none that a user would notice beyond the cosmetic ones listed in ui-review.md (rename field crowds the meta line at 412) and copy-check.md (empty state and trash toast both say "Vorlesung 1" for a moment).
