# Anti-slop: latex-panel (second loop)
Grep of TypesetPanel.svelte and TypesetBlock.svelte and viewed shots (light and dark).

- Gradients, glass, shadows, caps: none. pass
- Cartoon empty states: none; "Noch nichts zu lesen. Schreib auf die Seite, die Reinschrift folgt." is plain text (latex-panel-empty-412x915-paigares-dark). pass
- Skeleton: plain grey bars, no shimmer (latex-panel-loading-412x915-paigares-dark). pass
- Icons in inputs: none; the LaTeX field is a plain monospace textarea. pass
- Pills around metadata: course and date are plain text. The chosen reading gets a tint plus a check mark, not a pill. pass
- Sparkle or AI icon, "smart", "magic", "KI": none; recognition is Σ. pass
- Banned words: none. "Stimmt so" is plain.
- Structure kept: block outline, panel header rule.

Notes:
1. **cosmetic** The same-fix offer is a pastel-teal box around a button text (latex-panel-same-fix-412x915-paigares-light). Make it a plain secondary button or a text link.
2. **cosmetic** The alternative rows are grey-tinted blocks of formulas; the selected one adds a teal tint (latex-panel-check-decided-412x915-paigares-light). Allowed, since they are interactive; the check mark carries the state, not the tint.
First-loop note on chips equal to block tint: **closed**, "Andere Lesarten" label and check mark now separate them.

Open: 0 defects, 1 cosmetic (note 1; note 2 is allowed).

## After this report

Changed after these reports: an entry for several places shows the ink of each of them, a decided entry closes and the next one opens, the chosen reading leaves "Andere Lesarten", the offer to fix the same reading elsewhere is a button under "Lesart korrigiert.", the red line of the field is gone, and "Lesen als…" has one tick.
