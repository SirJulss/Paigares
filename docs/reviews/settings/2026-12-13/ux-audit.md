# ux-audit: Einstellungen (settings), loop 3

After polish 3. Exceptions of `.ux-profile.md` applied. Evidence: `../shots`, `../shots-en`, probes on the built UI (Chromium, `?mock=demo#/settings`, `latency=1500`), `../audit.log`, `../work/`.

| Skill | Result |
| --- | --- |
| page-patterns | Pass for the pattern (Settings, one column, stacked sections, no save button). The spec sentence "three sections fit on one screen at 1280 x 800" is still not true: the page is 1426 px tall in German; Gesten, Schreibhand, finger and helper lie below 800 px (F1). |
| viewports | Pass. Overflow 0 at 412, 800, 1280, R1; smallest touch target 48, mouse 40. |
| typography | Pass. Four sizes (14, 16, 20, 26) on ready shots, three on the pen shots at 412 and 1280, two on the error shots; weights 400, 500, 600. |
| spacing | Pass. 32 between stacked theme cards and sections, 8 inside a card. |
| colour-palette | Pass. Flat borders, no shadows, one accent; the accent ring on the theme sample is gone. |
| icon-buttons | Pass. One icon button (Zurück) from the registry; chevrons are row decoration. |
| keyboard | Pass. Tab order follows reading order; arrows inside radio groups; Escape folds the open pen row and focus returns to it (probe). The theme select has a visible focus ring. |
| forms | Pass. Visible labels, self-saving controls, error slot with `role=alert`. The save-error path is not reachable with the mock. |
| labels, verbs, errors | Pass. No OK; the load error says what happened, what is safe and one way out. |
| defaults | Pass. System for appearance and language. |
| loaders | Fail. `latency=1500`: the page is still empty for the whole wait (no header, no back arrow, no skeleton). `packages/ui/src/main.ts` still awaits `prefs.get` before it mounts any screen (F2). |
| empty-states | Not applicable. |
| motion, reduced-motion | Pass. No animation or timer at rest; the pen editor scroll is `behavior: instant`. |
| surfaces | Pass. The pen editor is a disclosure in place and covers nothing. At 412 and 1280 x 800 the header scrolls out of view while an editor is open; the editor itself is fully visible. No confirm dialogs. |

Findings: F1, F2, F10.
