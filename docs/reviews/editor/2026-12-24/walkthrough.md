# Walkthrough: editor, the states of 24 December 2026

User: a student with a second device, in a lecture. Basis: the shots and a browser run. Written by the agent that also made the changes of this round; the two raters are independent of it.

## Task 1: open a lecture whose slide is not on this device

| Step | Right thing | Notice | Connect | Progress |
| --- | --- | --- | --- | --- |
| 1. Open the lecture | yes | yes | yes | yes: a plain place shows where the slide belongs, the note says it is being loaded |
| 2. Write in the meantime | yes | partial: nothing says that writing is possible, but the pen is active | yes | yes: the ink stays in sight over the note |
| 3. The server does not have the file | yes: connect the other device | yes | yes: the sentence names the device by what was done on it, and what to connect it to | yes: the slide appears by itself |
| 4. No home server | yes: connect this device | yes | yes: the sentence names Einstellungen | yes |

Passed: 3 of 4 steps on all four questions; step 2 is partial. A link on the page would be a control the pen could hit, so the way stays in words.

## Task 2: close the window while ink is not saved

| Step | Right thing | Notice | Connect | Progress |
| --- | --- | --- | --- | --- |
| 1. Press X | yes | yes | yes | partial: up to 3 s pass before the question comes, the toast is there all the time |
| 2. Read the question | yes | yes: the title says what is wrong | yes | partial: why saving fails is not said |
| 3. Weiterschreiben | yes | yes: filled, first focus | yes | yes: the page is back, and so is the toast |
| 4. Trotzdem schließen | yes | yes: red text beside it | yes: "geht verloren" | yes |

Passed: 2 of 4 steps, steps 1 and 2 are partial.

## Acceptance criteria

1. Every slide in view that waits says so, readable over the page, at 412 px (spec: slide-wait, "on a phone").
2. Ink written over the note stays in sight (spec: slide-wait).
3. The place of a waiting slide has no rules (spec: slide-wait, "arrives by itself").
4. While the question is open, no toast repeats it; after Weiterschreiben the toast is back (spec: close-window).

A test with real students should confirm that "das Gerät, auf dem sie importiert wurde" is understood.
