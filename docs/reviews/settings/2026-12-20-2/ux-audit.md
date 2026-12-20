# UX audit: settings (rows Stift and Textmarker)

Scope: `packages/ui/src/screens/Settings.svelte`, `components/PenEditor.svelte`; shots `settings-{ready,pen,marker,loading,error}-*` (R1, 1280, 800, 412; light and dark); `metrics.json`. Profile: `.ux-profile.md` (draft). Pattern: Settings (Pattern 5) as in `docs/screens/settings.md`. Not run: keyboard, motion (no browser).

## Hard gate
1 banned list: pass. 2 modal: pass (the editors unfold in place). 3 zero-shift: n/a (the row opens and pushes content, by spec). 4 destructive: n/a. 5 copy: pass (state labels, no blame; save error says "Versuche es erneut"). 6 validation: n/a. 7 motion: unproven. 8 pattern: pass. 9 overflow: pass (overflow 0, smallest target 48; 40 on mouse-only 1280 per E5). 10 visual finish: pass (`settings-ready-412x915-paigares-light.png`).
Type: four sizes (14, 16, 20, 26) as the spec says; weights 400, 500 and 600 (three).

## Findings, ranked
1. DEFECT: the Breite slider's unfilled track is about 2.1:1 on the row surface in light (178 on 251) and 4.5:1 in dark. `settings-pen-r1-paigares-light.png`, `PenEditor.svelte:346`.
2. COSMETIC: the Stift row summary says "Füller, Tinte". "Tinte" is the name of the default colour, not a colour word, and the Textmarker row says "Gelb". A blue pen reads "Füller, Blau", so the same row changes sentence shape. `settings-pen-r1-paigares-light.png`, key `ink_ink`.
3. COSMETIC: in the two-column editor the colour dots are left aligned and leave a wide gap before Breite (7 dots use about 300 of 355 px; 5 marker dots use less than half). `settings-marker-r1-paigares-dark.png`.
4. COSMETIC: nothing confirms that a change was saved (spec: "every control saves itself"); only the row summary and dot change. `settings-pen-r1`.
5. COSMETIC: Gesten on 412 px: the two switch rows sit about 8 px apart and wrap to two lines, so they read as one block. `settings-ready-412x915-paigares-light.png`.
6. COSMETIC: three font weights on the screen (400, 500, 600); the typography rule asks for at most two or three, so this is within range but the 500 is hard to see.
7. COSMETIC: the group heading "Stift und Textmarker" repeats the two row names right under it.

## Domain skills
page-patterns: pass (Settings). colour-palette: pass (swatches on E8). typography: pass. spacing: note 5. labels: pass. forms: pass (no submit, each control saves). errors: pass (`settings-error-1280x800-paigares-light.png` offers "Erneut versuchen"). loaders, empty-states: n/a. keyboard, motion, reduced-motion: unproven. viewports: pass. icon-buttons, surfaces, verbs, defaults: n/a or pass without findings.

Counts: defects 1, cosmetic 6.
