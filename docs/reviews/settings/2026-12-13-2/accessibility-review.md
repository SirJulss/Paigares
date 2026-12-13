# accessibility-review: Einstellungen, loop 1 (13 December 2026)

WCAG 2.1 AA. Tools: axe-core (wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa) through loop-1/../axe.mjs, run against the loop-1 build; keyboard and DOM probe (loop-1/probe.mjs, probe2.mjs); the contrast gate lives in the theme build (`cargo xtask themes --check`) and was not touched.

## axe
States ready, pen editor open, error and loading, at 412x915 and 1280x800, light and dark: 16 runs, 0 violations of any impact. Loop 0's serious `aria-prohibited-attr` on the loading state is gone (the loading element is now a named section).

## Structure
- h1 Einstellungen, h2 Darstellung, Sprache, Schreiben, h3 Stifte, Gesten: no skipped level. `lang` follows the locale.
- Radio groups are fieldsets with legends (Hell oder dunkel, Sprache, Schreibhand, Mit dem Finger schreiben); switches have role switch with their text as label.
- Theme selects are native `select` with a label bound by `for`; the swatch is decorative inside the field.
- Pen rows are buttons with `aria-expanded` and `aria-controls`; Escape folds the row and focus returns to it (probe: focus on the row, `aria-expanded=false`).
- Focus order is reading order; nothing traps focus.
- Targets: 48 px with touch (nothing under 48 tall in the touch run); 40 px on a fine pointer (mouse or desktop pen), as the skill's mouse allowance. Text sizes: smallest 14 px.
- Colour is never the only carrier: pen rows carry their name and colour name ("Marker, Gelb"); selected options show a fill and a heavier label.

## Findings
1. The Sprache fieldset legend repeats the h2 "Sprache" directly above it, so a screen reader announces "Sprache" twice (heading, then group). Cosmetic.
2. On a fine pointer, pen users on R1 get 40 px targets (see ux-audit finding 1); this is the mouse allowance, so not an AA failure (WCAG 2.2 target size minimum is 24 px).
