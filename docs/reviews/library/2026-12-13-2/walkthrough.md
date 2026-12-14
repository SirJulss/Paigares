# Walkthrough: Bibliothek, loop 3 of the fresh round (13 December 2026)

Newcomer view, one flow at a time. Chromium e2e of this tree through the shared lock: 150 passed, 10 failed. All 10 failures are in tests/course-polish-3.spec.ts (the Kurs screen, being changed by another round at the same time); none touches the Bibliothek. The three core flows that start in the library passed: flows.spec "with pen events", "with the keyboard alone" and "with touch alone", as did library.spec, library-layout.spec and the Bibliothek tests of screens.spec.

## Flow 1: first start, create the first course and write (plan: 2 steps + typing)
1. Title "Kurse", message "Noch keine Kurse", body, one primary button "Kurs anlegen" (foot of the phone, inside the frame at 800 and 1280).
2. Press it: the message is replaced by the field "Name des Kurses" with its hint; Kurs anlegen and Abbrechen under it. Focus is in the field.
3. Type, Enter: Vorlesung 1 opens in the editor. 2 steps plus typing. An empty name shows "Gib dem Kurs einen Namen." under the field.

## Flow 2: open a course (every lecture)
Tap the row (72 px, chevron). One step. On the phone the newest course is the first row, visible without scrolling. Keyboard: Tab reaches the menu, the second Tab the first row, Enter opens it.

## Flow 3: create a further course
Menu, Kurs anlegen, type, Enter: 3 steps plus typing. The form shows the same layout as at the first start; on the phone the list stays visible under the field and Kurs anlegen is pinned at the foot. Abbrechen brings the list back. There is no visible Kurs anlegen once courses exist; that is a decision of the spec (R action, budget), not a defect of the build.

## Flow 4: Papierkorb or Einstellungen
Menu, then the item: 2 steps, labelled in words.

## Flow 5: loading and failure
Loading: title and menu at once, three skeleton rows after 100 ms in the list's place, which then fills without moving. Failure: heading, "Deine Notizen sind auf diesem Gerät sicher.", Erneut versuchen; one way out.

Result: all flows complete in the planned steps. No findings.
