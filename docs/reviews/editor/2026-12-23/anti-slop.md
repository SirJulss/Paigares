# Anti-slop: editor (second loop)
Checked by grep over Editor.svelte, PenEditor, EraserEditor, Popover, Floating, Menu and by shots against `.ux-profile.md`.

- Gradients, glass, `backdrop-filter`, glow: none. The selection halo is an outline image at 0.45 alpha, 2 px (packages/ink/src/render/overlay.ts:10-13, 125); in editor-selection-1280x800-paigares-dark it reads as an outline. pass
- Shadows: floating surfaces take the light-theme shadow only; dark has the edge highlight (editor-more-1280x800-paigares-dark). pass
- Cartoon empty states: none; a blank lecture is plain paper (editor-blank). The failed screen is a heading, a sentence and one button (editor-error-412x915-paigares-light). pass
- Pills around metadata: none. The page chip is plain text, transient (editor-ready-412x915 shows none at rest). pass
- All caps, emoji icons, sparkle or AI icon, "magic"/"smart": none. Icons are Lucide only; `scan-text` is reserved.
- "OK" buttons: none. Danger red only on trash rows.
- Icons inside inputs: none on this screen.
- Colour dots on pen buttons are the allowed ink-dot exception (E8).
- Structure: bar, popovers and selection toolbar are framed; nothing is a card grid.

Notes:
1. **cosmetic** Two near-identical rows "Seite in den Papierkorb" and "Vorlesung in den Papierkorb" in one list (editor-more-412x915-paigares-light) is a pattern copy, not slop; listed for the review of E1 only.
Dropped from the first loop: halo as glow (closed, it is the specified outline).

Open: 0 defects, 1 cosmetic (counted in the ux-audit list as item 6).

## After this report

Changed after these reports: page and arrow keys move through the lecture, so the defect on keyboard scrolling is fixed; "PDF hinzufügen…" has its own icon, the selection bar keeps its distance from the handles, and an ink dot over a slide has a rim of paper.
