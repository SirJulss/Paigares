# Walkthrough: trash core flows
User: a student who moved a page or lecture to the trash and wants it back, or wants it gone. Basis: shots (German, one lecture in the trash) and Trash.svelte; no live run.

## 1 Put a page back
1 Open the trash from the library (trash.open; not re-walked). Notice: the screen title "Papierkorb" and the count "1 Eintrag". A page row would read "Seite 4, Vorlesung 3" with "Programmieren, wird am 22. Januar 2027 gelöscht"; the shots show a lecture only (trash-ready-412x915-paigares-light).
2 "Wiederherstellen", a teal text button on the row (own line under the meta on a phone, beside it from a 560 px list). Right thing yes, notice yes, connect yes; the accessible name adds the item.
3 Result: the row goes, a toast "„Seite 4, Vorlesung 3“ ist wiederhergestellt." with Rückgängig (10 s), focus moves to the next row or the heading (Trash.svelte:restoreItem). Progress yes. The toast does not say where the page went. Not shown in a shot.
Pass 3/3 with a note.

## 2 Delete a lecture for good
1 Row ⋮ (tooltip "Mehr zu „Vorlesung 8“", 48 px on phone) opens a menu with one red row "Endgültig löschen" (trash-row-menu-412x915-paigares-light). Notice yes: the destructive action is apart from the restore button. Connect yes.
2 Dialog: "„Vorlesung 8“ endgültig löschen?", "Das lässt sich nicht rückgängig machen.", Abbrechen focused, danger button "Endgültig löschen"; bottom sheet at 412 with the danger button first and Abbrechen lowest, centred card at 1280 (trash-confirm-412x915-paigares-light, trash-confirm-1280x800-paigares-dark). Right thing yes. Connect partly: the text does not say that the lecture's pages and photos go with it.
3 Confirm: the row disappears, the count falls, focus goes to the row in its place or the heading. No toast. Progress weak but sufficient.
4 Esc or Abbrechen: nothing deleted, focus back on the ⋮.
Pass 3.5/4.

## 3 Empty the trash
1 Header ⋮ next to the title (trash-menu-412x915-paigares-light): one red row "Papierkorb leeren". Notice: the ⋮ is beside the title, not at the edge; a first-time user may look right. Connect yes once opened.
2 Dialog "3 Einträge endgültig löschen?" with the same body, button "Endgültig löschen" (not "Papierkorb leeren"). Right thing yes. No shot of this dialog.
3 After confirming: the empty state "Der Papierkorb ist leer" with how long things stay (trash-empty-412x915-paigares-light); the header ⋮ disappears. Progress yes.
Pass 2.5/3.

## Summary
About 9 of 10 steps clean. No blocked step. Not seen: a page row, a course row, a failed purge, the toast.

## Findings
- **cosmetic** Restore toast without destination.
- **cosmetic** Dialog body does not say what goes with a lecture; unused `purge_body` (de.json:480).
- **cosmetic** Header ⋮ beside the title; the dialog button differs from the menu verb.

## Acceptance criteria
1. The toast names the course ("… in Programmieren") or has "Öffnen".
2. The purge dialog for a lecture or a course says how many pages and photos go.
3. A shot exists for each of: page row, course row, restore toast, empty dialog, failed purge.
Confirm with real students; no session was run.
