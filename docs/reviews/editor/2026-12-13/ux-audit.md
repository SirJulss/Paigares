# ux-audit: editor (loop 3)
96 shots (12 states x 4 sizes x light/dark), metrics.json identical to loop 2 in every compared field, no cap hit. Skills checked: typography, spacing, colour-palette, icon-buttons, keyboard, forms, motion, reduced-motion, empty-states, loaders, viewports, surfaces, page-patterns (canvas exception E2).
Pass: controls at rest 6 / 10 / 10 (budget 8 / 12 / 12); page share 0.93, 0.956, 0.93, 0.948; targets 48 (40 mouse only); no overflow, no console errors; type sizes within five; icon buttons carry tooltip and aria-label; Esc returns focus; no gradients, glass, glow; behave-audit all 15 counts 0.
Findings
1. At 1280x800 and R1 the page sits flush left (x=2) with a grey strip on the right (about 30 px). Asymmetric spacing; the position comes from the ink engine mount. No effect on use: cosmetic.
2. The dark highlighter band (#494003) reads as a dim olive on the dark paper, and the marker is the emphasis pen. Theme token, packages/design.
3. icon-buttons: Lasso uses the Lucide lasso glyph, which reads as a speech bubble, and Ansicht uses an eye; the icon does not say what the control does. Registry icons.
4. icon-buttons: Seite in den Papierkorb and Vorlesung in den Papierkorb use the same trash-2 icon in the menu, so icons do not tell the two apart.
