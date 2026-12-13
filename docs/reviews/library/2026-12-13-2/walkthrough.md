# Walkthrough: Bibliothek, loop 1 of the fresh round (13 December 2026)

Newcomer view, one flow at a time. Step counts from the spec and the plan. The chromium e2e of this tree (101 passed, 18 failed; none of the failures is in a library or flows test) passed the three core flows that start in the library: flows.spec "with pen events", "with the keyboard alone" and "with touch alone", plus library.spec, library-layout.spec and the Bibliothek tests of screens.spec.

## Flow 1: first start, create the first course and write (plan: 2 steps + typing)
1. Title "Kurse", message "Noch keine Kurse", one primary button "Kurs anlegen". On the phone the button is at the foot, at 800 and 1280 inside the message.
2. Press it: the message is replaced by the field "Name des Kurses" with its hint; Kurs anlegen and Abbrechen under it (foot of the phone, below the field elsewhere). Focus is in the field.
3. Type, Enter: Vorlesung 1 opens in the editor. 2 steps plus typing. Empty name: "Gib dem Kurs einen Namen." under the field (e2e).

## Flow 2: open a course (every lecture)
Tap the row (72 px, chevron). One step. Keyboard: Tab reaches the menu, the second Tab the first row, Enter opens it.

## Flow 3: create a further course
Menu, Kurs anlegen, type, Enter: 3 steps plus typing. On the phone the form now takes the list's place with the buttons at the foot, as at the first start; the list returns with Abbrechen. A newcomer sees the same form in both cases. Open question 1 of the spec (no visible Kurs anlegen once courses exist) stands.

## Flow 4: Papierkorb or Einstellungen
Menu, then the item: 2 steps, labelled in words.

## Flow 5: loading and failure
Loading: title and menu at once, skeleton after 100 ms. On the phone the skeleton sits in a smaller frame low on the page and the loaded list then appears higher (see ux-audit finding 1). Failure: heading, "Deine Notizen sind auf diesem Gerät sicher.", Erneut versuchen; one way out.

Result: all flows complete in the planned steps. One finding, the loading shift (ux-audit.md, finding 1).
