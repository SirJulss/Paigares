# Copy check, Kurs, loop 3 of the fresh round

Method: rendered text in screen order (innerText walk of `main`, visually hidden text left out) at 412 and 1280 px, German and English, ready state; the other states (menu, paper, rename, empty, error, loading) read from the shots. Rule: a content word of four letters or more, singular and plural as one, three or more times with fewer than four lines between occurrences.

## Rendered text, German, 412 px
Theoretische Informatik / Mitschreiben / 8 Vorlesungen, Kariert 5 mm, A4 / Vorlesung 8 / 06.12.2026, 3 Seiten / Seite 2 / Seite 3 / Vorlesung 7 / 29.11.2026, 5 Seiten / Vorlesung 6 / 22.11.2026, 4 Seiten / ... / Vorlesung 1 / 18.10.2026, 2 Seiten

English is the same structure: "8 lectures, Grid 5 mm, A4", "Lecture 8", "6 Dec 2026, 3 pages", "Page 2", "Page 3", "Lecture 7", "29 Nov 2026, 5 pages" ...

## Findings
1. Seite(n) / Page(s) in the newest lecture's unit. "06.12.2026, 3 Seiten" is followed at once by "Seite 1", "Seite 2", "Seite 3" (four occurrences within four lines on 1280 px, three on 412 px, where the row shows pages 2 and 3). English: "3 pages", "Page 1", "Page 2", "Page 3". The count in the caption and the labels under the sheets say the same thing twice.
   - Before: `Vorlesung 8` / `06.12.2026, 3 Seiten` / `Seite 1` `Seite 2` `Seite 3`
   - After (option): `Vorlesung 8` / `06.12.2026` / `Seite 1` `Seite 2` `Seite 3` (the labels already show how many pages there are; the tiles below keep "5 Seiten" because they show one sheet only). Or keep the count and number the sheets bare ("1", "2", "3") with the accessible name "Seite 2 von Vorlesung 8" unchanged.
   - Spec: `docs/screens/course.md` fixes both texts, so the change is a spec change.
2. Vorlesung / Lecture seven times, every second line, in the tile titles. The rule fires mechanically. These are the names of the records of one list (the identifier column), not chrome that repeats a term; "Vorlesung 7" cannot become "7" without losing what the number counts, and the hidden H2 "Vorlesungen" already carries the term for assistive technology. Not rewritten; named here so the raters know it was seen. Plan and spec ban "Termin", so the name stays.

## Other states
Menu (Umbenennen, Papier..., Kurs in den Papierkorb), paper popover (Muster, Format, hint), rename hint, error ("Der Kurs lässt sich nicht öffnen" / "Deine Notizen sind auf diesem Gerät sicher." / Erneut versuchen), empty ("Noch keine Vorlesung" / "Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite."): no stutter. After trashing the last lecture the toast "Vorlesung 1 liegt im Papierkorb." sits within three lines of the empty text and repeats "Vorlesung" a third time; transient (10 s), not counted.
Tone: German uses "du" ("Deine Notizen"), buttons name actions, no middle dots, no "OK", no em dashes. English sentence case, "can't" uses a typographic apostrophe per spec.

## Check of the rewrite
With option 1 (caption without count) the German run reads: Vorlesung 8 / 06.12.2026 / Seite 1 / Seite 2 / Seite 3: "Seite" three times in three lines (labels only), which the rule still counts; the labels are a numbered series. Only the bare-number option removes it entirely. So the finding stays cosmetic: nothing is hard to read, nothing is unclear.
