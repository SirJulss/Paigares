# Anti-slop review of Koppeln (pair), 20 December 2026

Profile: `.ux-profile.md` banned list merged with the skill (glass, gradients, glows, cartoon empty states, confetti, all-caps labels, `title` tooltips, native dialogs, emoji icons, sparkle icons, shadows above 0.08 alpha or in dark, "OK" buttons, pastel pills, icons inside inputs, the words magic, smart, seamless).
Method: grep of `Pair.svelte`, `HomeServer.svelte`, `PairSheet.svelte`, `ConfirmDialog.svelte` for `backdrop-filter`, `gradient`, `border-radius: 999`, `text-transform`, inline `<svg>`, illustration, emoji: no match. `node tools/behave-audit/index.mjs`: "No count rose above the baseline". Shots in `/tmp/claude-0/s/148651424614/scratchpad/shots/pair-r1` (identity, show, section-ready, revoke, unreachable, done, loading viewed).

## Hard rules
| Rule | Result | Evidence |
| --- | --- | --- |
| Rainbow or multi-hue CTA | pass | primary is solid `--accent` (`pair-identity-1280x800-paigares-light.png`) |
| Glass blur | pass | no `backdrop-filter`; sheet and dialog use opaque `--surface-raised`, 1 px border, scrim |
| Cartoon people in empty states | pass | no illustration anywhere; failures use a titled text block (`pair-unreachable-412x915-paigares-light.png`) |
| Icons in inputs | pass | the two inputs hold text only; the only icons are the back chevron and two row chevrons that lead on |
| Pills around static metadata | pass | device meta is plain 14 px muted text (`pair-section-ready-412x915-paigares-dark.png`) |
| Structure kept | pass | device list keeps its frame and dividers; card keeps its border; no empty-looking list |
| Shadows | pass | `--shadow-3` is 0.08 alpha in light and `none` in dark (`themes.css:89,176`); dark uses a 6 % inset edge only |
| Banned words | pass | none of magic, smart, seamless in `de.json` or `en.json` |

## Findings
Defects: 0.
1. **Cosmetic.** The identity card and the failure block share one box style (1 px border, `--surface`, 16 px padding, label-weight heading), so a neutral confirmation and a failure look alike except for the text (`pair-identity-*` vs `pair-unreachable-*`). Not slop, but the failure has no cue besides words; a left rule or the danger heading colour would separate them. Source: `Pair.svelte` `.card, .block`.
2. **Cosmetic.** Product voice: "Paigares prüft den Heimserver.", "Paigares verbindet.", "Paigares hat nicht verbunden." speak of the app in the third person. Plain and spec-given; it reads a little like template microcopy next to the rest of the app's direct voice. Source: `pair_checking`, `pair_connecting`, `error_pair_fingerprint`.
3. **Cosmetic.** The slide-over is full height with a quarter of it used, leaving a large flat panel with no purpose (`pair-show-1280x800-paigares-light.png`). Emptiness, not decoration; listed because "full-height drawer" is a generic SaaS default. A shorter sheet on medium would match the phone's content-height sheet.

## Seen and fine
No gradients, no glow, no badge or chip, no all-caps, no emoji, no sparkle, no counters or fake numbers (the demo shows "7 Kurse" from mock data, which is real data of the mock home server and no note content). Mono face only for code and address. One accent colour; the danger colour appears only on the revoke button and on error text.

## Unproven
Hover and pressed states (no shots); the other themes of the 19 variants.
