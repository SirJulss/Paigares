# Copy check: Einstellungen, the states of 24 December 2026

Rendered order around the change, German: Handschrift lesen / Automatisch, Dieses Gerät, Aus / the line / Erneut versuchen / Heimserver. Written by the agent that also made the changes of this round; the two raters are independent of it.

| State | Deutsch | English |
| --- | --- | --- |
| Missing | Zum Lesen deiner Handschrift fehlt das Programm `llama-server`. Installiere es im PATH, dann findet Paigares es von selbst. Oder starte Paigares mit `PAIGARES_LLAMA_SERVER` und dem Pfad dazu. | To read your handwriting, this device needs the program `llama-server`. Install it on the PATH and Paigares finds it by itself. Or start Paigares with `PAIGARES_LLAMA_SERVER` set to its path. |
| Failing | Deine Handschrift wird nicht gelesen: Das Programm `llama-server` endet mit Code 127. Prüfe es oder installiere es neu. | Your handwriting is not being read: the program `llama-server` exits with code 127. Check it or install it again. |
| Android | Deine Handschrift wird auf diesem Gerät nicht gelesen. Die Tinte bleibt, wie sie ist. | Your handwriting is not read on this device. The ink stays as it is. |

## Stutter

- "Handschrift": label and line, twice. "lesen" and "gelesen": twice. Below the limit of three.
- "Gerät": the option "Dieses Gerät" and, on Android, "auf diesem Gerät". Twice.
- Missing: "Paigares" stands twice, plus the name of the variable. It is prose, and both sentences need their subject. Kept.

## Notes

- "Code 127" is not explained. It is the program's own number, useful to whoever searches for it; "Prüfe es oder installiere es neu" is the way on without knowing it.
- Neither name and not "Code 127" can break over a line.
- Nothing says when Paigares tries again: with pull request 155 it does so by itself, with pauses that grow, and the button does it at once.
- "Automatisch" and "Dieses Gerät" read the same as long as no home server reads; the line under them says who reads.
- "Erneut versuchen" says what happens and names no object; the sentence over it does.

Glossary, "du", no "OK": pass (`pnpm run i18n:check`).
