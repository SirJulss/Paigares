# Anti-slop: trash
Checked: Trash.svelte, ConfirmDialog.svelte by grep; shots in light and dark.

- Gradients, glass, glow, `backdrop-filter`: none. The dialog backdrop is the native `::backdrop` dim (trash-confirm-1280x800-paigares-dark). pass
- Shadows: the dialog uses `--shadow-3` in light; dark takes the edge highlight (ConfirmDialog.svelte). pass
- Cartoon empty states: none; "Der Papierkorb ist leer" and one sentence (trash-empty-412x915-paigares-light). pass
- Pills, badges, kind chips around metadata: none; the meta line is plain muted text. pass
- Card grid: no; one framed list. pass
- Icons: only the trash glyph in the red menu rows and the ⋮ and chevron; Lucide. No emoji, no sparkle. pass
- CTA colour: Wiederherstellen is a text button in accent; the danger button is the only filled red (trash-confirm-412x915-paigares-light); the retry in the error state is secondary. No rainbow. pass
- Banned words, caps, "OK": none. Tone is plain ("Das lässt sich nicht rückgängig machen.").
- Decorative motion: none.

Notes:
1. **cosmetic** Three of five states use the same red for rows and button; the menu row "Papierkorb leeren" with a trash icon is red even before the student has chosen anything (trash-menu-412x915-paigares-light). Allowed by the danger rule; keep red for the confirm button only if it feels heavy.
2. **cosmetic** Skeleton bars at row height with an empty actions area (trash-loading-412x915-paigares-light) show blank blocks where buttons will come; harmless.

Verdict: clean.
Open: 0 defects, 2 cosmetic.
