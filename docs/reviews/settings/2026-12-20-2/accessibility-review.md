# Accessibility review: settings (WCAG 2.1 AA)

Evidence: code (`Settings.svelte`, `PenEditor.svelte`), contrast measured from shots, `metrics.json`. Not run: screen reader, keyboard, 200 percent zoom.

## Findings, ranked
1. DEFECT, 1.4.11 non-text contrast: the slider's unfilled track is about 2.1:1 in light (178 on 251). `settings-pen-r1-paigares-light.png`, `PenEditor.svelte:346`. Fix: style the track with the strong border colour.
2. COSMETIC, 1.4.1 / 1.3.1: the selected swatch is shown by a double ring; the name is in `aria-label`, not on screen. The Stift row summary says the colour only when it is not the default ("Tinte"), so a sighted user cannot read the chosen colour in words. `settings-pen-r1-paigares-light.png`.
3. COSMETIC, 4.1.2: the row buttons (Stift, Textmarker) need `aria-expanded`; the spec says so and the code was not run to confirm. Check with a screen reader.
4. COSMETIC, 2.5.8: targets are 48 px on touch and 40 px with a mouse only (1280x800, E5); the profile asks AAA 44, met on touch.
5. COSMETIC, 1.4.12: the row summary uses 14 px secondary text at 5.7:1 (light) and 8.4:1 (dark); passes, but is the smallest text on the screen.

## Contrast (measured from shots)
| Element | Ratio | Needed | Pass |
| --- | --- | --- | --- |
| Row summary text, light | 5.7 | 4.5 | yes |
| Hint text "Paigares lädt neu", light | 5.4 | 4.5 | yes |
| Pressure note, light | 5.7 | 4.5 | yes |
| Row summary, dark | 8.4 | 4.5 | yes |
| Grey ink swatch vs surface, light | 5.9 | 3 | yes |
| Slider track, light | 2.1 | 3 | NO |
| Slider track, dark | 4.5 | 3 | yes |

## Keyboard and screen reader (from the spec and code, not run)
Rows open with Enter or Space; Escape folds and returns focus to the row; the slider has the label "Breite" and `aria-valuetext` "0,5 mm"; the swatches are radios with colour names; the segmented controls are radio groups. The theme select shows its swatch as a picture, not a control.

## Priority fixes
1. Slider track contrast. 2. Confirm `aria-expanded` and the live state with NVDA or Orca. 3. Name the colour in the summary.

Counts: defects 1, cosmetic 4.
