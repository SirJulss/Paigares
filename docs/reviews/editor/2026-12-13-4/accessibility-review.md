# Accessibility review (design:accessibility-review, WCAG 2.1 AA): Editor, loop 0 of the fresh round after a rework (short confirming round 13 December 2026, no polish loop).

- axe (wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa): 44 state runs (11 states, 412x915 and 1280x800, light and dark): 0 serious or critical, 0 errors. Raw result in loop-0/axe.json.
- Target size: smallest 48 px on touch on the three touch sizes; 40 px at 1280x800 only because that capture uses a mouse; the e2e checks 48 px with touch at that size.
- Names: every icon control has an aria-label; Zurück on wide sizes reads "Theoretische Informatik, zurück" and starts with the visible text (2.5.3); the screen is the main landmark with a hidden h1; page stack named "Seiten von Vorlesung 8".
- Keyboard: 1 to 4, E, L, Ctrl+Z, G, Esc covered by e2e; focus returns after Esc; V does nothing.
- Status: the toast has a fixed region that exists before its text; it stays 10 s with Rückgängig and Schließen.
- Contrast: the contrast gate was not rerun in this round (no token or theme file changed); the last passing run is in 2026-12-13-3/summary.md.
- Motion: reduced motion honoured; nothing animates at rest.

## Findings

None.
