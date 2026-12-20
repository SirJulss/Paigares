# Accessibility review: editor (WCAG 2.1 AA; the profile asks 2.2 AA and AAA target size on touch)

Evidence: code (`Editor.svelte`, `IconButton.svelte`, `PenEditor.svelte`, `Popover.svelte`), contrast measured from shots, `metrics.json`. Not run: screen reader, keyboard, zoom 200 percent.

## Findings, ranked
1. DEFECT, 1.4.11 non-text contrast: the unfilled slider track measures about 2.1:1 (178 grey on white, light theme). In dark it is about 4.5:1, so only light fails. `editor-pen-r1-paigares-light.png`, `PenEditor.svelte:346` (native range, accent-color only). Fix: style the track with `--border-strong`.
2. DEFECT, 1.4.11 state: the pressed (active) tool differs from the bar only by a tint of about 1.2:1 (223 on 245, light theme); the aria-pressed state is fine for AT. `editor-ready-800x1280-paigares-light.png`. Fix: accent underline or border.
3. DEFECT, 2.1.1 / 4.1.2 (to confirm): the colour/width popover is reachable only by activating the already-pressed tool. Keyboard and screen reader users get `aria-haspopup="dialog"` only after the tool is pressed (`Editor.svelte` haspopup), so the first press gives no hint. Fix: announce it in the description ("zweimal drücken für Farbe und Breite") or always set haspopup.
4. COSMETIC, 1.4.1 use of colour: the Stift and Textmarker are told apart by a small colour dot as well as the glyph; the glyphs do differ, so it passes. The 8 px dot (24 px icon) is the only colour sign of the current ink. `editor-pen-412x915-paigares-light.png`.
5. COSMETIC, 2.5.8 / 2.5.5: targets are 48 px on touch and pen, 40 px on mouse only (`metrics.json`, 1280x800). Within the profile (E5); AAA 44 is met on touch.
6. COSMETIC, 4.1.3: no live announcement when a swatch or width changes was found in code; the radio and slider announce their own value (`aria-valuetext` on the slider). Check with a screen reader.

## Contrast check (measured from shots)
| Element | Ratio | Needed | Pass |
| --- | --- | --- | --- |
| Pressed icon on its background, light | 12.4 | 3 | yes |
| Marker icon at rest, light | 14.4 | 3 | yes |
| Slider unfilled track, light | 2.1 | 3 | NO |
| Pressed tint vs bar, light | 1.2 | 3 | NO |
| Slider unfilled track, dark | 4.5 | 3 | yes |
| Popover heading text "Farbe", light | over 12 | 4.5 | yes |
| Yellow swatch edge vs dark popover | 8.8 | 3 | yes |
Pale marker swatches in the light popover (green, yellow) were not measured against white; they carry a visible border ring in `editor-marker-412x915-paigares-light.png`.

## Keyboard (from code; not run)
Toolbar `role=toolbar`; buttons have names and shortcuts; Popover is `role=dialog` without a trap, Esc closes and focus returns to the trigger (`Popover.svelte` header). Back has `aria-keyshortcuts`.

## Screen reader (from code)
Stift: "Stift, Füller, Tinte, toggle, pressed" (label, description, pressed). Swatches: `aria-label` colour name. Slider: label "Breite" with value "0,5 mm".

## Priority fixes
1. Slider track contrast. 2. Hint for the second press. 3. Check live announcements with NVDA or Orca.

Counts: defects 3, cosmetic 3.
