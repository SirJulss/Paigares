# Anti-slop: export (round 2)
Checked ExportSheet.svelte, ExportCard.svelte, StatusCard.svelte and `shots-B/export-*`. Result now: 0 defects, 0 cosmetic.
- Gradients, glass, glow: none; the scrim is flat. Card shadow is a token and not visible in dark.
- Progress bar: 4 px flat accent, drawn by `scaleX`, no shimmer.
- Errors: text and one button, no warning icon, no sad face.
- Format list: radios and text, no cards with icons; "Lern-PDF" is not marked with a sparkle.
- Pills: none. Caps and banned words: none (metrics `caps` empty).
- Thumbnails show the real pages, not stock art.
Verdict: clean.

## After this report

Changed after these reports: the thumbnails keep three columns on the phone, "Wähle mindestens eine Seite." stands in the footer above the button and no longer moves the pages by 33 px, and the progress card has Abbrechen beside its text.
