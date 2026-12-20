# Anti-slop: editor

Checked: `grep` for `backdrop-filter`, `gradient`, `border-radius: 999` in `Editor.svelte`, `PenEditor.svelte`, `Popover.svelte`; shots viewed; `.ux-profile.md` ban list.

## Hard rules
- Rainbow or multi-hue gradient on buttons: none found.
- Glass blur: none found. The popover uses a solid raised surface, a hairline border and `--shadow-2`. Pass.
- Cartoon people in empty states: none on this screen.
- Icons inside inputs: none (the slider and swatches carry no adorner).
- Pill containers around static metadata: none; the page indicator is plain text.
- Structure intact: the bar and the popover keep their frame and dividers.

## Findings
1. COSMETIC: the colour dot on the Stift and Textmarker icons is decoration only when it repeats the tool; here it is functional (shows the ink), so it stays. It is 8 px, small, and could be taken for a notification badge. `editor-pen-412x915-paigares-light.png`.
2. COSMETIC: the selected swatch has a double ring (dark ring plus gap); legible and not decorative, but heavier than the focus ring used elsewhere. `editor-marker-r1-paigares-dark.png`.
3. COSMETIC: `box-shadow: var(--shadow-2), var(--edge-highlight)` on floating surfaces (`Editor.svelte:1608`, `:1625`) adds an inner highlight edge; the profile allows soft shadows, so it is acceptable but is the one decorative touch.

## Verdict
No slop found. 0 defects, 3 cosmetic. The page is restrained as the profile asks.
