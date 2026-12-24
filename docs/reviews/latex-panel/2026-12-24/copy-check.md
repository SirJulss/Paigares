# Copy check: Reinschrift, the states of 24 December 2026

Rendered text in German and English, from the browser at 412 and 1280 px. Written by the agent that also made the changes of this round; the two raters are independent of it.

| State | Deutsch | English |
| --- | --- | --- |
| Missing | Zum Lesen deiner Handschrift fehlt ein Programm. | A program needed to read your handwriting is missing. |
| Failing | Deine Handschrift wird nicht gelesen, weil das Programm dafür nicht funktioniert. Den Grund nennen die Einstellungen. | Your handwriting is not being read because the program for it isn’t working. Settings give the reason. |
| Android | Deine Handschrift wird auf diesem Gerät nicht gelesen. Die Tinte bleibt, wie sie ist. | Your handwriting is not read on this device. The ink stays as it is. |
| Buttons | Einstellungen öffnen; Erneut versuchen | Open settings; Try again |

## Stutter

- Before: "Programm", "llama-server" twice and "Paigares" in three sentences. Now no word stands three times.
- "Einstellungen" stands in the text of the failing state and on the button of the missing one, never together.

## Notes

- The names one types and the exit code moved to Einstellungen (`docs/reviews/settings/2026-12-24/copy-check.md`).
- Nothing says when Paigares tries again: with pull request 155 it does so by itself, with pauses that grow, and the button does it at once.

`pnpm run i18n:check` passes.
