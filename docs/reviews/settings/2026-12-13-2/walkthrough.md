# walkthrough: Einstellungen, loop 1 (13 December 2026)

Flows the screen touches, from the plan's Settings job and the spec's acceptance criteria. Each was run in Chromium against `?mock=demo` with touch taps (412x915, touch), with a pen pointer sequence (pointerType pen, then click) and with the mouse. Probe: loop-1/probe.mjs. No console errors in any run.

| Flow | Steps from the settings screen | Result |
| --- | --- | --- |
| Change to dark (AC1) | 1 tap on Dunkel | `data-theme` becomes `paigares-dark` at once and is still dark after reload. Touch, pen and mouse all pass. |
| Pick a theme variant (AC2) | 1 tap on the field, 1 pick | Field shows the swatch and the name; only the picker of the chosen mode is offered (System shows both). |
| Change language (AC3) | 1 tap on English | The app reloads and the heading reads "Settings". |
| Edit a pen colour | 1 tap on the pen row (it unfolds in place), 1 tap on a colour | Row summary becomes "Marker, Grün" at once; Escape folds the row and returns focus to it. 2 steps. |
| Turn a gesture off (AC4 setting) | 1 tap on the switch | Switch goes from on to off. The effect in the editor is not part of this screen's shots. |
| Writing hand, finger mode | 1 tap each | Selected at once; the hint under it stays. |
| Keyboard (AC5) | Tab through the page | Reading order: Zurück, then 12 stops (appearance, two theme fields, language, four pen rows, two switches, hand, finger), one stop per radio group, as native radios do (arrow keys inside a group were not run by the probe). |
| Load failure | Erneut versuchen | Message with "Deine Notizen sind auf diesem Gerät sicher." and one button. |

Newcomer questions: what each group does is clear from its heading; the language hint warns before the pick, which is needed because the pick reloads. A theme choice under Hell or Dunkel shows one field only, which a newcomer reads as "this is the theme I am using". Nothing needed more than 2 steps.

Notes
- The chromium e2e suite has no settings flow driven with pen events or touch only (the settings tests use the mouse). The flows above were therefore run by the probe, not by the suite.
- On a fine pointer (pen on R1) targets are 40 px, see ux-audit finding 1.
- The gesture effect on the editor (two-finger tap) is covered on the Editor screen, not here.

No flow failed.
