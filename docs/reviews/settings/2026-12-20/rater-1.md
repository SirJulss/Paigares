Rubric ea3574be2877
Anchors: none. No anchor folder exists yet, so I skipped the anchor check.

Inputs I worked from:
- I looked at all 144 screenshots: 18 states × 4 viewports × light and dark.
- `consoleErrors` is empty in every metrics entry, and no caps were passed.
- **metrics.json counts too few controls.**
  - On the form it counts only `nav.back` (controlsAtRest 1). The Adresse field, the Code field and the main button are not counted and not listed under `unregistered`.
  - The settings-section states show 0, although "Mit Heimserver verbinden", "Weiteres Gerät koppeln" and "Erneut versuchen" can all be tapped.
  - The file also lacks labels, frequencies, contrast results, step counts and axe results. I counted controls myself from the images.
- **Contrast, measured by me on sample pixels (all pass):**
  - hint grey 5.4:1 (light) and 9.0:1 (dark)
  - error red 6.0:1 (light) and 6.4:1 (dark)
  - "Erneut versuchen" link 5.3:1 (light) and 7.2:1 (dark)
  - text in the amber warning box 12.4:1 (light) and 10.1:1 (dark)
- **Scope.** I rated the surfaces this change adds:
  - the "Mit Heimserver verbinden" form, with its states and the done page
  - the Heimserver section of Einstellungen
  - the "Weiteres Gerät koppeln" sheet or dialog
  - the "… trennen?" confirmation

  The rest of Einstellungen (Stifte, Gesten, Schreibhand and so on) is an existing screen outside this change, and I did not count it here.

### pair, 412x915
Zu viel auf dem Bildschirm? Nein: 4 controls at rest on the form (Zurück, Adresse, Code, main button), 2 on the done page, 1 row added to Einstellungen, 2 in each context sheet (limit 6). Only the task's own controls are shown. All of them are R actions, but this is an R-only screen reached through Einstellungen.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 7/10
Caps: none from metrics.json and none visible.
- Seitenanteil does not apply (no page on this screen).
- Smallest target 48, smallest text 14 px, no overflow, no console errors.
- Empty, loading, error and offline states are all captured.
- Schritte and axe could not be checked: there is no data for them.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (form) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Adresse (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Code (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Heimserver prüfen / Mit Zuhause verbinden / Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Zurück ‹ (done page "Verbunden mit Zuhause") | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | After success, going back to a finished form has no use. Can't tell if it leads to the form or to Einstellungen. Could merge into "Zu den Kursen" or a "Fertig" button. |
| Zu den Kursen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Mit Heimserver verbinden (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Weiteres Gerät koppeln (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Dieses Gerät / Android / Windows (list rows, not counted) | Ja | Nein | Nein | Ja | Ja | Ja | Ja | Ja | The › promises a detail page, but the only next step captured is the "„Android“ trennen?" confirmation. With names that are only the OS, a second Android device can't be told apart. |
| Erneut versuchen (offline link) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — (the only underlined text link in Einstellungen) |
| Koppel-Link kopieren / Neuen Code zeigen / Erneut versuchen (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — (no "Kopiert" feedback state was captured) |
| Schließen (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| „Android“ trennen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |

- **The sheet's instruction contradicts its own warning (main finding).**
  - The sheet says "Öffne auf dem neuen Gerät Einstellungen › Heimserver › Mit Heimserver verbinden". Then the amber box says "Vorerst kann sich nur Paigares auf diesem Computer verbinden".
  - The device list next to it shows "Android" and "Windows" as gekoppelt, which also contradicts the warning.
  - A phone user who follows the instruction types http://127.0.0.1:8795. They get "Keine Antwort von http://127.0.0.1:8795 … Prüfe die Adresse und den Heimserver", which blames the server and does not say this address only works on the server's own computer.
  - The warning also puts a framed, coloured, 4-line box on every pairing. Together with the instruction, that is 8 lines of text in the sheet.
- **Order is reversed.** The sheet shows Code, then Adresse. The form asks for Adresse, then Code. The user copies between devices in the opposite order.
- **The form intro is hard to read.** "Adresse und Code zeigt ein verbundenes Gerät unter … , den ersten Code paigares pair auf dem Heimserver." The sentence starts with the object and the second half has no verb. It does not say that `paigares pair` is a command to run on the server. On the phone it takes 3 dense lines.
- **Uneven gaps in the form.**
  - intro → "Adresse": 32 px
  - Adresse hint → "Code": 53 px
  - Code hint → button: 60 px

  The Code group looks like a separate section.
- **Errors look different in the sheet and the form.** "Der Code ist abgelaufen." and "Gerade kam kein Code vom Heimserver." are plain body text in the sheet. The form shows the same kind of error in red.
- **Chevrons don't line up.** The ▾ in the Stift rows is centred at x≈366; the › in the Heimserver rows at x≈374. Trailing icons in neighbouring sections don't share an edge. Cosmetic.
- **Worth keeping through any fix:**
  - errors that name the cause and the next step and say "Deine Notizen sind … sicher"
  - the wrong code arrives selected, ready to retype
  - the destructive button names the device ("„Android“ trennen")
  - the main button names the server it found ("Mit Zuhause verbinden")

### pair, 800x1280
Zu viel auf dem Bildschirm? Nein: 4 controls at rest on the form, 2 on the done page, 1 row in Einstellungen, 2 in each dialog. Only the task's own controls.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 7/10
Caps: none (same checks as on 412x915; smallest target 48).

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (form) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Adresse (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Code (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Heimserver prüfen / Mit Zuhause verbinden / Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Zurück ‹ (done page) | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Destination after success unclear. Duplicate exit next to "Zu den Kursen". |
| Zu den Kursen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Mit Heimserver verbinden (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Weiteres Gerät koppeln (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Device rows (list rows, not counted) | Ja | Nein | Nein | Ja | Ja | Ja | Ja | Ja | › leads to "… trennen?", not to details. OS-only names. |
| Erneut versuchen (offline link) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Koppel-Link kopieren / Neuen Code zeigen / Erneut versuchen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Schließen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| „Android“ trennen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |

- The flow findings from 412x915 apply unchanged: instruction vs. warning, Code/Adresse order, intro wording, the device-row ›, and the done page's Zurück.
- Gaps in the form are 32 / 53 / 48 px.
- The form stops at x=600, while its parent page Einstellungen runs to x=776. The child page doesn't share the parent's right edge.
- The main button (320 px) lines up with the narrow Code field, not with Adresse (576 px). That gives three widths in one short form.
- In the "abgelaufen", error and loading dialogs, the missing "Gilt bis" line leaves a 61 px empty band above the buttons. With the line, the gaps are 21 and 29 px.

### pair, 1280x800
Zu viel auf dem Bildschirm? Nein: 4 controls at rest on the form, 2 on the done page, 1 row in Einstellungen, 2 in each dialog.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 7/10
Caps: none. Smallest target 40 px (mouse viewport, threshold 40), 14 px text, no overflow, no errors.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (form) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Adresse (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Code (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Heimserver prüfen / Mit Zuhause verbinden / Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Zurück ‹ (done page) | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Destination after success unclear. Duplicate exit. |
| Zu den Kursen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Mit Heimserver verbinden (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Weiteres Gerät koppeln (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Device rows (list rows, not counted) | Ja | Nein | Nein | Ja | Ja | Ja | Ja | Ja | › leads to "… trennen?". OS-only names. |
| Erneut versuchen (offline link) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Koppel-Link kopieren / Neuen Code zeigen / Erneut versuchen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Schließen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| „Android“ trennen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |

- Same flow findings as 412x915.
- The form (x 252–828) sits at the left of the 776 px Einstellungen column. The left edge is shared, but the right side is empty with no visible reason.
- The ▾ in the Stift rows is centred at x≈998; the › in the Heimserver rows at x≈1006 (8 px apart).
- Same 61 px empty band in the "abgelaufen", error and loading dialogs.

### pair, r1 (1920x1080)
Zu viel auf dem Bildschirm? Nein: 4 controls at rest on the form, 2 on the done page, 1 row in Einstellungen, 2 in each dialog.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 7/10
Caps: none. Smallest target 48, 14 px text, no overflow, no errors.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (form) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Adresse (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Code (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Heimserver prüfen / Mit Zuhause verbinden / Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Zurück ‹ (done page) | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Destination after success unclear. Duplicate exit. |
| Zu den Kursen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Mit Heimserver verbinden (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Weiteres Gerät koppeln (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Device rows (list rows, not counted) | Ja | Nein | Nein | Ja | Ja | Ja | Ja | Ja | › leads to "… trennen?". OS-only names. |
| Erneut versuchen (offline link) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Koppel-Link kopieren / Neuen Code zeigen / Erneut versuchen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Schließen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| „Android“ trennen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | — |

- Same flow findings as 412x915.
- Same left-weighted form (x 572–1148) inside the 572–1348 column.
- Same 61 px empty band in the dialog when "Gilt bis" is absent.

Why Praktikabilität is 7 on every viewport: no measured check fails. But there are five practicality findings, more than the 2–3 that 8 allows:
- instruction vs. warning, which leads into an error that blames the server
- Code/Adresse order reversed
- device-row ›
- done-page Zurück
- intro wording

This is below the tier bar of 8.

### Five most important changes
1. **"Weiteres Gerät koppeln" sheet and dialog, all viewports: combine.**
   - Merge the amber warning into the instruction. While the address is http://127.0.0.1, the text should say to open Paigares *on this computer*, not "auf dem neuen Gerät".
   - Remove the separate 4-line box.
   - In the form, make the unreachable error for a 127.0.0.1 address say that this address only works on the server's computer.
2. **"Weiteres Gerät koppeln", all viewports: move** "Adresse" above "Code", so the sheet matches the form's order.
3. **"Mit Heimserver verbinden" intro, all viewports: shorten and split** into two sentences. One says where address and code come from. The other says to run `paigares pair` on the Heimserver for the first device.
4. **Device rows (Dieses Gerät / Android / Windows), all viewports.**
   - Remove the › or replace it with a visible "Trennen" action, so the row doesn't promise a detail page it doesn't open.
   - Add a distinguishing device name next to the OS.
5. **Form spacing and the dialog's empty band, all viewports: move.**
   - Use one gap step between intro, Adresse, Code and the button (now 32 / 53 / 48–60 px).
   - Let the dialog close up when "Gilt bis" is absent (now a 61 px band).

I changed no files. The only files I wrote are two small measuring scripts in /tmp/claude-0/s/148651424614/scratchpad/rater-tools/.
