# Cognitive walkthrough of Koppeln (pair), 20 December 2026

**Who:** one student (the owner's profile in `docs/plan.md`), owns a laptop and a tablet, takes handwritten notes, has set up a cloud app before, has never seen a home server screen. The tech level beyond that is an assumption: the home server is theirs, so they know or can look up its address.
**Version judged:** running app on the mock backend, via 144 shots in `/tmp/claude-0/s/148651424614/scratchpad/shots/pair-r1`, plus code. Not judged: real network timing, real keyboard, screen reader.
**Four questions:** R right thing, N notice it, C connect label to goal, P progress visible. A step passes only with four yes. After a no, the walk continues as if it worked.

## Flow A: "Connect my second device to my home server" (new device, with a code)
| # | Step | R | N | C | P | Reason |
| --- | --- | --- | --- | --- | --- | --- |
| A1 | Library, Einstellungen, find "Mit Heimserver verbinden…" | y | n | y | y | Section sits below Stifte, Gesten, Schreibhand; at 800x1280 it is at the very foot (`pair-revoked-800x1280-paigares-light.png`). Label is clear once found. |
| A2 | Type the address | y | y | n | y | Hint example is `http://127.0.0.1:8795`, the same text as the field's value (`pair-identity-1280x800-paigares-light.png`). A newcomer reads it as "this is what I type", but their server is another machine. The other device's slide-over shows the real address, nothing here says so. |
| A3 | Leave the field; card "Heimserver „Zuhause“" appears | y | y | y | y | Card is the progress. No button press needed, but the button still says "Heimserver prüfen" until then; unclear whether to press it. |
| A4 | Type the code from the other device | y | y | y | y | Label, hint "Gilt 10 Minuten". The other device shows `K7QM-4XPA` with a hyphen; the field takes it with or without. |
| A5 | Press "Verbinden mit Zuhause (127.0.0.1:8795)" | y | y | y | y | Label names the target. Long hosts (a tailnet name) untested: no shot. |
| A6 | Read "Verbunden mit Zuhause", press "Zu den Kursen" | y | y | y | n | "7 Kurse werden hochgeladen." never turns into done, and nothing says the new device now appears in the list (`pair-done-1280x800-paigares-light.png`). |
Passed 3 of 6. Failed: N at A1; C at A2; P at A6.

## Flow B: "Let my other device in, and send it the link" (connected device)
| # | Step | R | N | C | P | Reason |
| --- | --- | --- | --- | --- | --- | --- |
| B1 | Einstellungen, Heimserver, "Gerät koppeln…" | y | y | y | y | Row with chevron, under a clear status line (`pair-section-ready-412x915-paigares-dark.png`). |
| B2 | Read code, address, "Gilt bis 13:52" | y | y | y | y | Code is the largest thing; focus lands on it (`pair-show-1280x800-paigares-light.png`). |
| B3 | Press "Koppel-Link kopieren" | y | y | n | n | Label does not say where the link goes or that it must be sent by hand. The only feedback is a toast that a modal `<dialog>` covers (`ToastHost.svelte` is not in the top layer). Judged from code; not in any shot. |
| B4 | Send the link, paste it into the address field of the new device | y | n | y | y | The slide-over hint only says "gib Adresse und Code ein" and never names the link; the link route is mentioned only on the new device's hint. |
| B5 | Press "Verbinden mit …" | y | y | y | y | The pasted link fills code and address and checks, nothing connects alone. |
Passed 3 of 5. Failed: C and P at B3; N at B4.

## Flow C: "It did not connect, try again"
| # | Step | R | N | C | P | Reason |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | See why it failed | y | y | y | y | "Der Heimserver ist nicht erreichbar", notes safe, check address and net (`pair-unreachable-412x915-paigares-light.png`). |
| C2 | Decide what to fix | y | n | n | y | Message says "Prüfe Adresse und Netz" but the address field above looks untouched and valid; no hint which part is wrong. |
| C3 | Press "Erneut versuchen" | y | y | y | y | The one primary now says so. A status line "Paigares prüft…" appears after 100 ms. |
| C4 | Wrong code: read "Der Code stimmt nicht… Noch 3 Versuche." and retype | y | y | y | y | Field selected, address kept (`pair-code-wrong-412x915-paigares-light.png`). |
| C5 | Too many wrong codes (429) | y | y | n | y | "Zeige … einen neuen Code" is clear, but the old code stays in the field and nothing says the new one will be longer (16 characters) (`pair-rate-limited-412x915-paigares-dark.png`). |
| C6 | Connect fails after the card (`pair.failed`) | ? | ? | ? | ? | No shot; the card gives way to the message, so the target is no longer shown above "Erneut versuchen". Not judged. |
Passed 3 of 5 judged. Failed: N, C at C2; C at C5.

## Summary
Passed 9 of 15 judged steps (3 + 3 + 3; C6 not judged). Fails by question: Notice 3, Connect 4, Progress 2, Right thing 0.

## Findings
1. **Defect, high.** B3, no feedback on copy and an unclear label. Principle: feedback (Norman), visibility of system status (Nielsen 1). Place `PairSheet.svelte`, `ToastHost.svelte`. Fix: confirm inside the sheet; label or hint says "Sende den Link an das neue Gerät."
2. **Defect, medium.** A2, example equals the typed value and is loopback. Principle: mapping, match with the real world (Nielsen 2). Place `pair_address_paste_hint`. Fix: example that differs from a field value; say the address is shown on the other device.
3. **Defect, medium.** B4, the sheet hint omits the link. Principle: signifier. Place `pair_show_hint`. Fix: "…gib Adresse und Code ein oder füge den Koppel-Link ein."
4. **Defect, low.** A6, done page has no outcome. Principle: feedback. Fix: after upload, one line "Alle Kurse sind synchronisiert" or a link to Einstellungen › Geräte.
5. **Defect, low.** C2, unreachable message does not point at the address. Fix: add the tested address to the block ("Keine Antwort von http://…").
6. **Defect, low.** C5, no word that the new code is longer. Fix: add "Der neue Code ist länger."
7. **Cosmetic.** A1, Heimserver is the last section of a long settings page. Fix: anchor or earlier place.
8. **Cosmetic.** A3, primary says "Heimserver prüfen" after the check already ran on blur.

## Acceptance criteria
1. After "Koppel-Link kopieren", a visible, announced confirmation appears inside the open sheet within 100 ms.
2. The address hint's example never equals a value that fits the field as a default, and a new-device user can tell where to read the address.
3. The slide-over hint names both ways: type address and code, or paste the link.
4. The done page states what happens next and where the new device shows.
5. The unreachable block names the address that was tried.
6. The rate-limit message says the new code is longer.
A group session or a test with real users should confirm these; this pass was one reviewer from shots and code.
