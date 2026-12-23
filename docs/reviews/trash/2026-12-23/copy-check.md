# Copy check: trash (rendered German and English)
German from shots (trash-ready, -empty, -error, -loading, -menu, -row-menu, -confirm at 412x915 and 1280x800); English read from `packages/i18n/messages/en.json` (no English shots exist).
Rendered order, ready: Papierkorb / Mehr zum Papierkorb / 1 Eintrag / Vorlesung 8 / Programmieren, wird am 22. Januar 2027 gelöscht / Wiederherstellen / Mehr zu „Vorlesung 8“. Menus: Papierkorb leeren; Endgültig löschen. Dialog: „Vorlesung 8“ endgültig löschen? / Das lässt sich nicht rückgängig machen. / Abbrechen / Endgültig löschen. Empty: Der Papierkorb ist leer / Kurse, Vorlesungen und Seiten bleiben hier 30 Tage, danach löscht Paigares sie endgültig. Error: Der Papierkorb lässt sich nicht laden / Deine Notizen sind auf diesem Gerät sicher. / Erneut versuchen.

## Stutter test (3 or more times within 4 lines)
- "löschen/gelöscht": ready row meta "gelöscht" plus, in the dialog, title "endgültig löschen?", button "Endgültig löschen": 3 in 4 lines (trash-confirm-1280x800-paigares-dark). **cosmetic**
- "Papierkorb": title, header ⋮ tooltip, menu row "Papierkorb leeren", empty text: 3 in the empty and menu states; the title and the tooltip are the same noun by design. Acceptable.
- "endgültig": empty body and the dialog; different states. Pass.
- Every row repeats "wird am … gelöscht"; with ten rows the same phrase appears ten times. **cosmetic**

## Findings
1. **cosmetic** Row meta "Programmieren, wird am 22. Januar 2027 gelöscht": the date phrase repeats on each row; "Programmieren, bis 22. Januar 2027" (en "Programming, until 22 January 2027") is shorter, though "bis" is weaker than "wird gelöscht". Source de.json:630.
2. **cosmetic** The dialog button "Endgültig löschen" after the menu row "Papierkorb leeren" (de.json:95 and the registry label): name the button after what the student chose, "Papierkorb leeren", when the dialog came from the empty action.
3. **cosmetic** "Das lässt sich nicht rückgängig machen." (de.json:638) tells nothing the title does not; use `purge_body`-style text with the pages and photos that go (de.json:480, unused on this screen).
4. **cosmetic** Restore toast „Vorlesung 8“ ist wiederhergestellt. (de.json:640) has no place; "„Vorlesung 8“ ist wieder in Programmieren." says it.
5. **cosmetic** Dialog error is the generic "Das hat nicht geklappt. Deine Notizen sind auf diesem Gerät sicher." (de.json:211); for a purge it should say that the item is still in the trash.
Pass: no exclamation marks, "Bitte", "OK", "wir", "Termin"; sentence case; items named by kind ("Vorlesung 8", "Seite 4, Vorlesung 3"); dates written out, never 12/01/2027.
English (en.json): "Delete “Lecture 8” permanently?", "This can’t be undone.", "will be deleted on 22 January 2027", "The trash is empty", "The trash can’t be loaded": plain and consistent with German; curly quotes used.

Before and after: "Das lässt sich nicht rückgängig machen." becomes "Die 4 Seiten und 2 Fotos der Vorlesung werden gelöscht. Das lässt sich nicht rückgängig machen."
Open: 0 defects, 5 cosmetic.
