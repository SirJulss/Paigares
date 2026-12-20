# Anti-slop: settings

Checked: `grep` for `backdrop-filter`, `gradient`, `border-radius: 999` in `Settings.svelte` and `PenEditor.svelte`; shots viewed; `.ux-profile.md` ban list.

## Hard rules
- Rainbow or multi-hue gradients on buttons: none.
- Glass blur: none.
- Cartoon people: none (the error state is text and one button, `settings-error-1280x800-paigares-light.png`).
- Icons in inputs: the theme select carries a swatch chip (three dots of the theme) as its leading picture. It is functional (shows the choice) but it is a decorative-looking icon in an input; the rule bans decorative leading icons, and this one is information. Keep, note.
- Pills around static text: none; the "angepasst" mark in the list is plain text.
- Structure intact: the row card, row dividers and the theme field keep their frames.

## Findings
1. COSMETIC: the swatch chip in the theme field is a small picture inside a field; on a skim it looks like a decorative adornment. `settings-ready-r1-paigares-light.png`. Fix: none needed if it stays tied to the selected theme.
2. COSMETIC: the Stift and Textmarker row icons carry a colour dot; they are the same icon as the editor's bar, so they are consistent and not decorative.
3. COSMETIC: the card around the two rows has a very light fill and a hairline; it is the one raised surface on a flat page. Acceptable; a plain divider would do too.

## Verdict
No slop found. 0 defects, 3 cosmetic.
