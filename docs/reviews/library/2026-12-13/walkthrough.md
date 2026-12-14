# walkthrough, Bibliothek, loop 3 (newcomer's view; Chromium, mock data; uncalibrated)

Core flows touching this screen: (a) first start, create the first course and write (e2e "with pen events", "with the keyboard alone", "with touch alone": all passed in Chromium, 14 of 14); (b) open a course from the list; (c) create another course from the menu; (d) reach Papierkorb and Einstellungen from the menu; (e) recover from a load error.

1. First start. The newcomer sees "Kurse", the card "Noch keine Kurse" with one sentence on what to do and one on where the notes live, and a full-width primary Kurs anlegen at the foot (phone) or inside the card (wider). One tap shows the labelled field; the hint names an example; Enter creates and opens Vorlesung 1. Two steps plus typing, as the plan says.
2. Mistakes. An empty name shows "Gib dem Kurs einen Namen." under the field after blur or send; the first keystroke clears it. Abbrechen sits under the button on the phone and returns the focus.
3. Opening a course. Seven rows with name, meta and chevron; the whole row is the target (72 px). Clear what a tap does.
4. Creating another course. The newcomer has to find Kurs anlegen under the three dots (spec open question 1). The menu opens with it first, and the form appears as the first row of the list frame with the count line above it. Accepted by the spec, to be watched in the owner's lecture test. Not counted as a finding.
5. Error. The heading says what failed, the sentence says the notes are safe, one primary action Erneut versuchen at the foot on the phone.
6. Keyboard open on the phone. The card, field and both buttons stay visible at 412x585; nothing hides behind the keyboard.

Findings: none on the flows. The demo data still shows the same date on all seven rows, so "newest first" cannot be judged from the screen (see ui-review finding 2).
