# Anti-slop: settings (second loop)
Checked: Settings.svelte, Segmented, Switch, PenEditor by grep; shots in light and dark.

- Gradients, blur, glow: none. Shadows: none on the card, hairline frame (settings-pen-1280x800-paigares-light).
- CTAs: only the filled "Erneut versuchen" in the error state.
- Pills around metadata: none. Segmented controls are a hairline frame with equal segments and a tinted selected one, not pastel pills.
- Icons in inputs: **cosmetic** the theme select leads with a swatch (Settings.svelte:~197-216; settings-ready-412x915-paigares-light). Functional and specified, but outside the profile's "search and clear" rule and no exception is recorded.
- Colour: swatches show the real ink colours (E8); selected-segment text uses the accent on a tint.
- Cards: one framed card for the two pen rows; the rest are flat sections. No grid of identical cards.
- Switch: plain, no decoration. Banned words: none. Caps: none. Emoji: none.
- New reader group: three equal segments and a muted line; no badge or "smart" language.
Verdict: clean apart from the swatch.
Open: 0 defects, 1 cosmetic.

## After this report

The line under "Handschrift lesen" no longer names the model file: it says who reads ("Dieses Gerät liest deine Handschrift."), or that the model is missing and how big it is.
