# Polish, loop 1: Koppeln (pair), 20 December 2026

After the first rating (both raters: Minimalismus 8, Gesamtwirkung light 7, dark 7, Praktikabilität 7; bar 8) and the six reports beside this file. Fixed: every finding the reports mark as a defect, and the raters' top changes. Not rated here; the next loop rates the result. `docs/screens/pair.md`, "As built in Test 2", has the behaviour as it is now.

Files: `packages/ui/src/screens/Pair.svelte`, `components/PairSheet.svelte`, `components/HomeServer.svelte`, `components/Button.svelte`, `lib/server.ts`, `packages/i18n/messages/{de,en}.json`, `e2e/tests/pair.spec.ts`, `lib/server.test.ts`.

## Defects from the reports

| Finding | What was wrong | Change |
| --- | --- | --- |
| ux-audit 1, walkthrough 1 (B3), accessibility 1, ui-review 1 | "Koppel-Link kopiert." was a toast. The toast lives in the page, which the modal dialog makes inert and covers: not seen, not heard. | The confirmation is inside the dialog, which is in the top layer: for 2 s the pressed button says "Koppel-Link kopiert", and a polite live region inside the dialog says it. No toast (on phones a toast at the bottom would also cover the sheet's buttons). The e2e test checks the label, that the button is what a pointer at its centre hits (`elementFromPoint`, not only DOM visibility), and the dialog's live region. The copy fallback without the asynchronous clipboard puts its field into the open dialog, since an inert field cannot be selected. |
| accessibility 2 | The answer of the home server and the button's new label were silent. | The page's one polite live region says "Heimserver „Zuhause“ antwortet. 7 Kurse werden hochgeladen. …" when the check answers. |
| accessibility 3 | A check that failed on leaving the address pulled focus back from the code field. | Focus moves to a field only when the form was sent; otherwise focus stays and the live region says why. New e2e test. |
| accessibility 4 | The expiry text was inserted together with its `role="status"`. | One live region exists in the dialog from the start and is filled on expiry, on copy and when no code comes. |
| accessibility 5 | Required fields and the code's length were not told. | `aria-required` on both fields; the code hint says "8 Zeichen". |
| ux-audit 2, walkthrough 2 (A2), ui-review 2 | The hint's example was the loopback address and equal to the field's value; an `http://` address of another machine dead-ended. | Example `https://zuhause.example.ts.net`, and the hint says where the address is read (a connected device, Gerät koppeln, also as the link). The https error gives the way out: "Diese Adresse braucht https://. Hat dein Heimserver noch keine, kann sich nur Paigares auf seinem Computer verbinden." |
| ux-audit 3 and 4, ui-review 3 | The button moved when the status line appeared and again when the card was inserted. | No status line and no card (see the raters' changes); nothing on the form moves between states. The e2e tests compare the positions of both field lines and the button across ready, answered, checking and mistakes. |
| ui-review 4, walkthrough 5 (C2) | After a failure the page no longer showed what Erneut versuchen retries, and "Prüfe Adresse und Netz" did not point at the address. | Failures of the home server show in the address line, right under the address: "Keine Antwort von http://127.0.0.1:8795. …"; a failed connect names the home server ("Das Verbinden mit Zuhause hat nicht geklappt."). |
| walkthrough 3 (B4), copy-check 5 | The dialog's hint omitted the link and named the wrong row. | "Öffne auf dem neuen Gerät Einstellungen › Heimserver › Mit Heimserver verbinden. Gib dort Adresse und Code ein oder füge den Koppel-Link ein." |
| walkthrough 4 (A6) | The done page did not say what happens next. | Second line: "Das läuft im Hintergrund weiter. Dieses Gerät steht jetzt unter Einstellungen › Heimserver." |
| walkthrough 6 (C5) | Nothing said the new code is longer. | The rate-limit message ends "…, er hat dann 16 Zeichen." |
| copy-check 1 | "Geräte", "Gerät" and "gekoppelt am" in three lines in a row. | Heading "Gekoppelt", rows "seit 08.12.2026", own row "Dieses Gerät, seit 10.11.2026" (English: "Paired", "since"). |

## The raters' top changes

| Change | Done |
| --- | --- |
| Busy state in the button, no inserted status line | After 100 ms the button says "Prüft …" or "Verbindet …" with `aria-disabled` (keeps focus; a press does nothing). The status line is gone; the live region stays, visually hidden. |
| One reserved line under each field | Hint, mistake, answer and failure share one grid cell under the field; the hint stays in it, hidden, so the cell keeps the hint's height. Every message was measured against the hint at 360, 375, 390, 412, 430, 480, 600, 700, 800, 1000 and 1280 px in German and English: none is taller. "Noch 3 Versuche." follows on the same line. The hint is two lines on wide screens and three on phones, not one: the example, where to read the address and the link do not fit one line at 412 px. |
| "Mit Zuhause verbinden", the address once, one face | The button has no host. The answer moved from a card into the address field's line, so the address shows once, in the field; no monospace copy of it. The dialog shows its address in the UI face too. |
| Gerät koppeln without size jumps or an empty band | A centred dialog from 600 px up, like the revoke dialog (the spec's slide-over is recorded as changed in "As built"), and the bottom sheet below; both as tall as their content. One frame in every phase: loading, code, expired and no code have the same height at 360, 412, 800 and 1280 px (measured; an e2e test checks it on the phone). Copy already holds its place while the code loads. |
| Loopback address for the new device | Under the address: "Mit dieser Adresse kann sich vorerst nur Paigares auf diesem Computer verbinden. Andere Geräte brauchen eine https://-Adresse." Hint example is https://. |
| Code field | The hint says where a code comes from in both cases: "Ein verbundenes Gerät zeigt ihn unter Gerät koppeln, beim ersten Gerät der Heimserver mit paigares pair." The rater's idea that the code is only needed when another device is connected does not hold: the first device also pairs with a code, which the server CLI prints (open question 2), so the field stays visible. |
| Trennen at the row end on phones | Rows are 72 dp with Trennen at the end on every width. The own row keeps Trennen: the spec's table defines its dialog ("„Dieses Gerät“ trennen?"), and it is the only way to unpair this device from the app. |
| One outline on error fields | With focus, the ring takes the danger colour and the border is the plain one; without focus, the red border. |
| Erneut versuchen in one style | Primary in the form, the dialog and the section (the section had secondary). |
| Show-error contradicted "Verbunden" | "Gerade kam kein Code vom Heimserver." with "Deine Notizen sind auf diesem Gerät sicher." instead of "Ohne Verbindung zum Heimserver gibt es keinen Code." |

## Cosmetic, done because they were quick

- "…" and a chevron on one row: "Mit Heimserver verbinden" (opens a page) has the chevron and no ellipsis, as the pen rows; "Gerät koppeln…" (opens a dialog) has the ellipsis and no chevron. The toast after a removal uses the same label.
- Orphan words: the help lines and the dialog's texts use `text-wrap: pretty`; the code hint no longer ends in "Gilt 10 / Minuten.".

## Left as they were

- ui-review 7, walkthrough 7: Heimserver is still the last section of Einstellungen (cosmetic; moving it changes the Einstellungen screen).
- ui-review 9, ux-audit 10: the form is still a 576 px column on wide windows (cosmetic; the spec's one column).
- anti-slop 2: "Paigares prüft den Heimserver." and "Paigares verbindet." are now only in the live region. Visible lines keep Paigares as the subject where the app is what cannot connect (https, loopback, and the certificate messages of WireGuard-TLS).
- ux-audit: "Zu den Kursen" stays (cosmetic).
- accessibility 7: focus still lands on the address field on open and on the code in the dialog (spec choice).
- copy-check 4 and the English "Pair device…", "Paired", "Unpair": one word family in three forms; the glossary has these terms.
- `ToastHost.svelte` is unchanged: no toast is shown while the dialog is open any more. A toast from elsewhere (a removal reported by the home server) that arrives while any modal dialog is open is still drawn under it; that is a matter of the toast, not of this screen.
