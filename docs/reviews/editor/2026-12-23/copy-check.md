# Copy check: editor (rendered German and English, second loop)
Rendered order, bar: Zurück / Theoretische Informatik, Stift, Textmarker, Radierer, Lasso, Rückgängig, Hinzufügen, Reinschrift, Mehr. Pen popover: Stiftart / Füller Kugelschreiber Bleistift / Farbe, Tinte / Breite, 0,5 mm. ⋮: Seitenübersicht, 157 % + Seitenbreite, Exportieren…, Mit dem Finger schreiben, Einstellungen…, Seite in den Papierkorb, Vorlesung in den Papierkorb. Phone ⋮ adds "PDF hinzufügen…", Reinschrift, Lasso.
Shots are German only; English read from `packages/i18n/messages/en.json`.

## Stutter test (3 or more times within 4 lines)
No word reaches three. "Papierkorb" twice in two adjacent rows, "Seite" in Seite / Seitenübersicht / Seitenbreite (distinct words). Pass.

## First loop, rechecked
- "Füller, Tinte" (name says nothing about colour): **open** (de.json:320 `ink_ink`, :476 `pen_summary`).
- "Hinzufügen" (+) beside "Einfügen" (paste): **open** (de.json:51, :27).
- Two names for the PDF action: **open**; "PDF hinzufügen…" (de.json:53, the "+" and the phone ⋮) and "PDF importieren…" (de.json:73, palette and Kurs) are one action under two verbs. The old third name "PDF…" now only labels the "+" menu row when it holds several entries (Editor.svelte:1518).
- Ellipsis spacing: **open**; "Wird gelesen …", "Prüft …", "Verbindet …" (de.json:505, 396, 400) take a space, "Hinzufügen…", "Exportieren…" do not.
- "Lasso ist an / Beendet die Auswahl" state and action mixed: not rechecked in a shot; dropped.
- New zoom copy: "Zoom 157 %" as the spoken label, "157 %" visible (de.json:721-722); en "Zoom 157%" without the space, correct for English.

## Findings
1. **cosmetic** "Füller, Tinte": name the colour ("Füller, Schwarz"; en "Fountain pen, Black"). Source de.json:320, pens.ts summary.
2. **cosmetic** One verb for adding a PDF: "PDF hinzufügen…" everywhere.
3. **cosmetic** "Hinzufügen" and "Einfügen" sit in the same phone ⋮ near each other; glossary should pick one meaning per verb (Hinzufügen = new content, Einfügen = paste).
4. **cosmetic** Ellipsis spacing differs between the progress texts and the menu items; use one form.
5. **cosmetic** Failed-lecture screen: "Die Vorlesung lässt sich nicht öffnen" does not name the lecture (de.json:177).
No exclamation marks, no "Bitte", no "OK", no "wir": pass. English: "Colour", "Trash", "Fit width": consistent British.

Before and after: "Füller, Tinte" becomes "Füller, Schwarz".
Open: 0 defects, 5 cosmetic.

## After this report

Changed after these reports: page and arrow keys move through the lecture, so the defect on keyboard scrolling is fixed; "PDF hinzufügen…" has its own icon, the selection bar keeps its distance from the handles, and an ink dot over a slide has a rim of paper.
