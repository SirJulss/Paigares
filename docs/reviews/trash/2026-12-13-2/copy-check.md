# copy-check, Papierkorb, loop 0 (German shots/ and English shots-en/)

Method: all 56 + 56 shots of the rendered text, plus `packages/i18n/messages/{de,en}.json` keys `trash_*`.

## Stutter check (same word in elements close together)

| Place | German | English | Verdict |
| --- | --- | --- | --- |
| H1 and empty heading | Papierkorb / Der Papierkorb ist leer | Trash / The trash is empty | Spec text. One word repeated at two levels of the same page, once in the title, once in a sentence. Not a stutter inside a block. |
| Row | Vorlesung 8 / Programmieren, wird am 12. Januar 2027 gelöscht | Lecture 8 / Programming, will be deleted on 12 January 2027 | No repeated word. |
| Row actions | Wiederherstellen, ⋮ | Restore, ⋮ | Fine. |
| Dialog | „Vorlesung 8“ endgültig löschen? / Das lässt sich nicht rückgängig machen. / Abbrechen, Endgültig löschen | Delete “Lecture 8” permanently? / This can’t be undone. / Cancel, Delete permanently | "endgültig löschen" in title and button is the intended echo: the button names the action the title asks. |
| Error | Der Papierkorb lässt sich nicht laden / Deine Notizen sind auf diesem Gerät sicher. / Erneut versuchen | The trash can’t be loaded / Your notes are safe on this device. / Try again | Fine. |

## Other checks

- Dates written out in both languages ("12. Januar 2027", "12 January 2027"), no numeric dates, no middle dots. Proportional figures in the meta line and count line.
- du / you; no "Bitte", no exclamation marks; buttons name the action; no "OK".
- Count line: "1 Eintrag" / "1 item" (plural forms exist for both).
- Accessible names: "„Vorlesung 8“ wiederherstellen" and "Restore “Lecture 8”" contain the visible label (WCAG 2.5.3 holds).
- Tooltips: "Mehr zum Papierkorb" / "More for the trash"; "Mehr zu „Vorlesung 8“" / "More for “Lecture 8”". Parallel in both languages.
- German and English catalogues have the same keys (i18n:check is part of CI).
- Note on the spec, not the UI: the copy table row for `trash_load_error_title`, `trash_load_error` joins title and body with "; Deine". The UI correctly shows two lines with "Deine" starting a new sentence. The English cell has the same join. No product change.

No copy defect found in the product.
