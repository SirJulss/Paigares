# Copy check: editor, the states of 24 December 2026

Rendered text in German and English, from the browser at 412 and 1280 px. Written by the agent that also made the changes of this round; the two raters are independent of it.

| State | Deutsch | English |
| --- | --- | --- |
| On its way | Die Folie wird vom Heimserver geladen. | Loading the slide from the home server. |
| Not on the server, or spoiled there | Der Heimserver hat die PDF dieser Folie nicht. Verbinde das Gerät, auf dem sie importiert wurde, mit dem Heimserver. | The home server doesn’t have this slide’s PDF. Connect the device it was imported on to the home server. |
| No server | Die PDF dieser Folie ist nicht auf diesem Gerät. Verbinde es in den Einstellungen mit dem Heimserver. | This slide’s PDF isn’t on this device. Connect it to the home server in Settings. |
| Question, title | Deine letzte Änderung ist nicht gespeichert | Your last change is not saved |
| Question, text | Wartest du hier, versucht Paigares es weiter und schließt dann von selbst. Schließt du trotzdem, geht verloren, was du zuletzt geschrieben oder geändert hast. | If you wait here, Paigares keeps trying and then closes by itself. If you close anyway, what you last wrote or changed is lost. |
| Buttons | Trotzdem schließen, Weiterschreiben | Close anyway, Keep writing |

## Stutter

- Notes: no word three times. "Heimserver" stands twice in the second one, because the sentence says what to connect to what.
- Question: "schließen" stands twice in the text and once on the button. The text is prose, and the clause "Schließt du trotzdem" repeats the button on purpose, so that it is clear which button loses ink. Kept.
- Before this round the toast and the question said "nicht gespeichert" and "versucht es weiter" at the same time. The toast waits now.

## True in every case

- "Sie kommt, sobald das Gerät verbunden ist" is gone: a spoiled copy on the server counts as not there, and the device with the good file does not replace it (`crates/core/src/blobs.rs`, `bring`).
- "Wartest du hier" is the condition: the window closes by itself only while the question is open; after Weiterschreiben it stays (`packages/ui/src/lib/closing.svelte.ts`, `stay`).

Glossary, "du", no "OK", no "Bitte", no exclamation mark: pass (`pnpm run i18n:check`).
