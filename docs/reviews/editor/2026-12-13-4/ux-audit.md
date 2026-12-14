# UX audit (vectorlab-ux-skills:ux-audit): Editor, loop 0 of the fresh round after a rework (short confirming round 13 December 2026, no polish loop).

Working set: editor at 412x915, 800x1280, 1280x800, R1, light and dark, 11 states, German and English. Exceptions E2, E5 to E8 of .ux-profile.md apply. Inputs: loop-0/shots, shots-en, metrics.json, docs/screens/editor.md.

| Skill | Result |
| --- | --- |
| page-patterns | Canvas exception E2, no panels. Pass. |
| surfaces | Pen and eraser popovers anchored and non-modal, page overview a slide-over (full screen on compact), trash by 10 s undo toast, no dialog. Pass. |
| icon-buttons | Bar controls are square icon buttons with tooltip and aria-label; no labelled toolbar control left. Pass. |
| keyboard | e2e covers 1 to 4, E, L, Ctrl+Z, G, Esc and V (opens nothing). Pass. |
| viewports | No overflow; page share 0.93 / 0.956 / 0.93 / 0.948; smallest target 48 (40 at 1280x800 only because that capture uses a mouse). Pass. |
| typography, spacing, colour-palette | Semantic tokens only (behave audit 0 raw values); no shadow on dark paper. Pass. |
| motion, reduced-motion, loaders, empty-states, errors, verbs | Nothing animates at rest; error state names the cause, what is safe and one action. Pass. |

Checked against the last round's findings: the toast now sits at the bottom centre on every width (above the bottom bar on 412x915, 16 dp above the window edge elsewhere) and no longer covers the top of the page; the zoom row shows Strg+0 on the mouse sizes; Vorlesung in den Papierkorb is last in the menu behind its own separator.

## Findings

1. R1 and wide windows: at Seitenbreite the page fills about 1,900 px, handwriting looks about 2.5 times tablet size and only the top part of an A4 page fits (editor-ready-r1). Not cosmetic. Known, covered by the owner's written exception (2026-12-13-2/decision.md).
2. Selection toolbar: the icon of "Auf Seite verschieben…" (file-input) cannot be guessed; its name shows only on hover or a 500 ms long press. Not cosmetic. Known, accepted in the decision.
3. Zoom row in ⋮: a zoom-out icon in the icon column and the label Seitenbreite between two icons reads as a label first and a button second; on touch sizes it has no shortcut text. Not cosmetic. Known, accepted in the decision.
4. 412x915 bar at rest: the reserved Wiederholen slot leaves a gap of about 117 px between Rückgängig and ⋮ against about 58 px elsewhere (editor-ready-412x915). Cosmetic, known.
