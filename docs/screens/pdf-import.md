# Screen: PDF importieren (Import PDF)

| Field | Value |
| --- | --- |
| Id | `pdf-import` |
| Milestone | Test 2 (27 December 2026) |
| Scope tier | v1 (plan, "Umfang": "PDF-Folien mit Schreibplatz darunter"); Test 2 brings "Datei wählen" and dropping into the window, not the "+" sheet (plan, 15 December 2026); from Test 3 the editor's entry is "+" › PDF… in the bar (owner decision of 19 December 2026, `editor.md`) |
| Spec status | built (20 December 2026): drop on Bibliothek, Kurs and editor, "+" › PDF… in the editor, ⋮ › PDF importieren… in Kurs, "Datei wählen" through `pdf.choose` (ADR-0049), pdf.js (ADR-0050); open questions 7 to 10 answered in the build (below) |
| Beauty tier | rare (bar 8): every action of the new surfaces is W or R (ADR-0036). The ⋮ menus of two frequent screens gain one row each; their resting controls do not change (see "Changes to other specs") |
| Depends on | `course`, `editor`, `library` (where the entries and the drop live); the PDF backend (page backgrounds, text extraction, blob store); `search` (the text found afterwards) |

## Job

In the first week of a course the student gets the slide PDF (about 3 MB, 30 pages) from the lecturer, mostly on the laptop. They drop it onto the window, or pick it with "Datei wählen", and want to write under the slides in the next lecture. About once a week in the first weeks of a course (W: `ins.pdf` and `import.pdf` in ux-design-system.md; the plan's registry table has no row for it, so that document decides); mouse, keyboard or finger and pen on the convertible. The screen says what happened and keeps the notes safe.

## Decision: its own screen or a change to Bibliothek or Kurs?

Neither a page nor a change to the resting layout of a frequent screen. The import is an action with three short-lived surfaces (a drop hint, a progress card, a result toast), one tiny chooser, and two menu rows. Reasons, from the plan and `.ux-profile.md`:

- The plan's flow table gives slides no screen: "drop the PDF onto the session: 0 steps, or + → PDF → file: 2 + file".
- The plan kept the "+" sheet for 0.6; since the owner's decision of 19 December 2026 "+" comes to the editor bar with Test 3, holding Bild… and PDF… (`editor.md`). Bibliothek and Kurs hold no resting control for importing: an R or W action at rest is not allowed (P3), and the Kurs screen has three controls at rest by design.
- A PDF belongs to a lecture, so the destination is known from where the student is. Only the library has no destination.

So: a new spec for the surfaces, the registry action `pdf.import` in the ⋮ menu of Kurs and of the editor (in the editor from Test 3 in the "+" popover instead of ⋮, one route), and a drop target on the whole window of Bibliothek, Kurs and the editor. The two menu rows are the "visible alternative" to dragging (WCAG 2.5.7).

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`, `vectorlab-ux-skills:loaders`.

- **Pattern:** surfaces, no page. The system file dialog for "Datei wählen"; an inline progress card; a toast; for the library only, a small panel to choose the course, in the middle of the window on medium and expanded and above the foot on compact.
- **Where the pages go** (decided by the owner, 19 December 2026; no destination field):

| Where | Destination | Why |
| --- | --- | --- |
| Editor, any lecture | appended after the last page of the open lecture | never shifts a page the student wrote on; the plan's flow "drop onto the session" |
| Kurs | a new lecture, numbered next, dated today, that holds the pages | the week-1 case: one PDF, one lecture. A student who wants the slides in an older lecture opens it and drops there |
| Bibliothek | the chooser asks for the course (newest first, no row looks chosen before the student moves to one), then as Kurs | the library has no destination |
| Einstellungen, Papierkorb, other screens | not a drop target; the drop is ignored and the webview never opens the file | the file would otherwise replace the app window |

- **Pages made from the PDF:** a landscape slide becomes one page with the slide at the top, full width, and empty writable paper below it ("Schreibplatz darunter"); a portrait PDF page becomes one plain page with the PDF as its background. Pages with a PDF background are always light, with the light ink set (plan, "Folien- oder Fotohintergrund"). Layout and the `meta.bg` record belong to the PDF backend; this spec fixes what the student sees.
- **Anatomy of the surfaces:**
  1. **Drop hint**, while a file is dragged over the window (`dragenter` to `dragleave`; event-driven, no timer): a 2 px outline in `--accent` around the window area, set off from the dimmed page by a 2 px line in `--bg` inside it (the accent alone had 1.3:1 there in the light theme), and one line in the middle on `--surface` with `--border`: "PDF hier ablegen: in Vorlesung 9" (editor), "PDF hier ablegen: neue Vorlesung" (Kurs), "PDF hier ablegen, dann Kurs wählen" (Bibliothek: the course is asked next). The page behind is dimmed by the scrim, and the label floats with the edge and shadow of every floating surface. While an import runs the label does not invite: "Ein anderer Import läuft noch.", without the accent outline (design round of 23 December 2026). Fades in through opacity (100 ms); with reduced motion it simply appears. Not shown while the pen is down.
  2. **Progress card**, bottom edge of the window on compact, bottom end on wider widths, `--z-toast` (on compact it steps back while a menu or popover is open, so ⋮ stays usable during an import), 384 px wide at most: the file name (truncated in the middle, so ".pdf" stays), the line "Seite 12 von 30", the button Abbrechen beside these two lines, so the card stays low over the paper, and under them a 4 px bar filled by `transform: scaleX`; Esc in the card is Abbrechen too. It is the status card of the export as well (`StatusCard.svelte`: one width, one place for the title, ✕ and the buttons), and both stand in one stack at the window's bottom edge (`Notices.svelte`), so neither the other card nor the toast covers it: the import card above the export card, the toast above both below 1,392 px and beside them from there. It is announced as a status; the page behind stays usable, so a student can keep writing while a large deck imports. While the pen is down the card does not repaint, and it catches up at pen-up (plan, P5).
  3. **Result toast**: "30 Seiten zu Vorlesung 9 hinzugefügt" with the actions Öffnen and Rückgängig (on a phone in a second row, so the text has the full width), 10 s, waits while the pen is down and for 2 s after. If the PDF held no text, a second line: "Die PDF enthält keinen Text. Die Suche findet darin nichts."
  4. **Error card**, the progress card's place, stays until dismissed: the heading says what happened, one line what is safe, one way out, ✕ (Schließen) at the end of the title, and in the row of the buttons Erneut versuchen where a retry can work, or PDF wählen… where only another file helps (`multiple`, `not_pdf`, `too_large`, `unreadable`, `encrypted`, `expired`): it opens the file dialog for the same place, and the card stays until a file is chosen; Esc closes it.
  5. **Course chooser** (Bibliothek drop only): the heading "In welchen Kurs?", under it the file name and page count ("Folien_VL3.pdf, 30 Seiten"), the list of courses in one-line rows, and Abbrechen. It is a question, so it is a modal dialog and the library lies dimmed behind it (loop 2 of 23 December 2026: its rows are the same names, and a press beside the card opened a course). 448 px wide, in the middle of the window on medium and expanded, the full width at the foot on compact. The list grows until all courses fit; in a window too low for that it scrolls, and its height is so many whole rows and a half, so the cut row says that more follow. The list has the focus but no frame, and no row is active before the first arrow key; ↓ goes to the first course, ↑ to the last, a row the keys reach scrolls into view, Enter and Space pick, Esc and Abbrechen cancel (the file is not imported). After the choice the focus goes to that course's row in the Bibliothek, after a cancel back to where it was.
- **Narrow line:** below 600 px the progress card and the toast are full width above the bottom edge (clear of the editor's bar and of the on-screen keyboard); the chooser stands at the foot in the same width. On touch there is no drag and drop, so "Datei wählen" in the ⋮ menu is the way, and it opens the Android or system picker.
- **Left out in Test 2:** the PDF entry of "+" (Test 3, `editor.md`), exercise sheets from a dropped PDF (0.6; the plan's "Blatt anlegen" flow), several files at once, dropping images (from Test 3 an image dropped onto a page of the editor is placed where it lands, `editor.md`; elsewhere it stays `drop.rejected`), importing from a link, choosing a page range, a preview before the import.
- **Page share:** not applicable; the card sits over the paper only at its edge and never over the writing area while the pen is down (it is dismissed from the pen path by not repainting).

### Three concepts for what a drop does (CLAUDE.md, "An open design question")

The plan says only "PDFs kommen über 'Datei wählen' oder Ziehen ins Fenster". The flow table counts a drop as 0 steps.

| Concept | What happens | For | Against |
| --- | --- | --- | --- |
| A, always ask | A sheet opens with the file, a destination (new lecture or an existing one) and the button "PDF importieren" | The destination is always visible; one place for options later | One extra step on every drop (1 instead of 0); a dialog-like surface for a three-second job |
| B, context decides, no question | The drop imports at once into the place the table above names; progress card, result toast with Rückgängig | 0 steps as in the flow table; the toast's undo makes a wrong choice cheap; fits "nothing pops up" | A wrong destination is learned from the toast; the library has no context |
| C, context decides, ask only in the library | B for editor and Kurs, the chooser for the library | 0 steps where the context is clear; asks only where it must | Two behaviours to learn |

Decided by the owner, 19 December 2026: C (the table above). Where the destination is known, B's speed counts and Rückgängig covers a mistake; the library has no destination, so the question is real there. If the owner's test shows wrong destinations, move to A.

## Behaves

Skills: `ui-ux-behaves:ui-ux` with `ui-ux-passive`, `ui-ux-active` and `ui-ux-dialog`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Window | `drop.hover` | a file is dragged over | the drop hint of the screen |
| | `import.busy` | a second drop, or PDF importieren… while an import runs | the toast "Ein anderer Import läuft noch. Versuche es gleich noch einmal."; the running import and its card go on; no file dialog opens |
| | `drop.rejected` | more than one file, or a file that is not a PDF (from Test 3, in the editor: neither a PDF nor a PNG, JPEG or WebP image; the editor then shows its own messages "Paigares fügt hier nur PDFs und PNG-, JPEG- und WebP-Bilder hinzu." and, for several files including an image with a PDF, "Lege eine Datei nach der anderen ab.", `editor.md`) | the error card: "Lege eine PDF nach der anderen ab." / "Das ist keine PDF." with "Paigares importiert hier nur PDFs." |
| Entry | `action.pick` | `pdf.import` from ⋮ (Kurs; editor until Test 3) or from "+" › PDF… (editor from Test 3) | the system file dialog, filtered to `.pdf`; cancel does nothing and returns focus to where the import started: ⋮, or "+" when it started from "+" |
| Progress | `import.reading` | after the file is chosen | the progress card at once; "Seite 0 von 30" becomes "Seite 12 von 30" as the pages are read; before the page count is known the line says "PDF wird geöffnet" |
| | `import.cancel` | Abbrechen | the card closes at once, also while a read of the file has not answered; nothing was added (the import is one change at the end) and no page goes to the trash; no toast |
| | `import.done` | all pages saved | the card closes, the result toast shows; the pages exist in the lecture; thumbnails and the search index follow in idle time |
| Errors | `import.tooLarge` | file over the blob limit or over the page limit | error card "Die PDF ist zu groß." and the numbers: "Die PDF hat 600 MB, erlaubt sind 256 MB." or "Die PDF hat 2.400 Seiten, erlaubt sind 2.000." Way out: "Teile die PDF in kleinere Dateien." Nothing was added |
| | `import.unreadable` | corrupt, truncated or unsupported PDF | "Paigares kann diese PDF nicht lesen." and "Öffne sie in einem PDF-Programm und speichere sie neu." |
| | `import.encrypted` | password-protected | "Die PDF ist mit einem Passwort geschützt." and "Entferne den Schutz und importiere sie erneut." |
| | `import.saveFailed` | the store could not write (disk full, permission) | "Paigares konnte die Seiten nicht speichern. Es wurde nichts hinzugefügt." and "Gib Speicher frei und versuche es erneut." with Erneut versuchen. Existing notes are untouched (P2) |
| | `import.interrupted` | the app closes or crashes mid-import | on the next start nothing of the import exists and no half lecture is shown (acceptance 6) |
| Chooser | `table.ready` | Bibliothek drop | the course list; no row active |
| | `table.empty` | Bibliothek drop with no course | no chooser: the error card "Lege zuerst einen Kurs an." with the way out Kurs anlegen (the library's own action) |
| Toast | `action.undo` | Rückgängig | the new pages (or the new lecture) go to the trash (E1: reversible, nothing is deleted); a toast "Import rückgängig gemacht." is not shown, the pages simply vanish and the trash holds them 30 days. A page that was there before the import, and any page the student wrote on since, stays and only loses the slide behind it (23 December 2026) |
| | `import.again` | the same PDF into a lecture that shows it | the toast "Diese PDF ist schon in Vorlesung 9." with Öffnen, without Rückgängig; nothing was added |
| Errors | `import.expired` | the granted file is gone (the grant was used or pushed out, the file moved) | "Paigares kann die Datei nicht mehr lesen." and "Wähle sie noch einmal aus oder lege sie erneut ab." |
| | `import.failed` | anything else went wrong | the general message ("Das hat nicht geklappt. Deine Notizen sind auf diesem Gerät sicher.") with Erneut versuchen; "Gib Speicher frei" only for a full disk |
| Page | `slide.waiting` | the editor shows a slide page whose PDF is not on this device (the pages came from the home server before their file; ADR-0051) | in place of blank paper, a plain place without the paper's rules where the slide will lie, with a hairline around it (the page edge of light paper), and a note in the middle of its part on screen, printed in grey on the paper without a ground, so the ink under it stays in sight; every waiting slide in view has its own, and a screen reader hears the text once: "Die Folie wird vom Heimserver geladen.", or "Der Heimserver hat die PDF dieser Folie nicht. Verbinde das Gerät, auf dem sie importiert wurde, mit dem Heimserver." (also when the server's copy is spoiled, so it says neither why nor promises that the file comes), or without a home server in reach "Die PDF dieser Folie ist nicht auf diesem Gerät. Verbinde es in den Einstellungen mit dem Heimserver." No spinner, no link, no button, not an error; the pen writes through it. When the file arrives the slide is drawn and the note goes, without leaving the lecture |

Rules to check: while the pen is down nothing here interrupts or repaints (P5); no dialog (everything is reversible: Abbrechen before the end, Rückgängig after); errors state what is safe and offer one way out (P7); the file's content is never logged, and the file name stays out of crash reports.

## Compare

Skill: `ui-design-review:ui-compare`. The UXKIN tools were not connected in this session, so no real product journey was opened (ui-compare: no screens described that nobody saw). Platform conventions: note apps either open a sheet that asks where to put a dropped file, or import into the open document and show a toast with undo. Paigares takes the second where the destination is known and the first (the chooser) only in the library, because the plan counts a drop as 0 steps.

| Product | How it solves this moment | Worth taking over? |
| --- | --- | --- |
| Goodnotes | not opened | unknown |
| Notability | not opened | unknown |
| OneNote or Samsung Notes | not opened | unknown |
| Xournal++ or another open-source peer | not opened | unknown |

What Paigares does differently, and why: see the paragraph above; it rests on conventions, not on a product I looked at.

## Copy

Skills: `design:ux-copy`, then an `unslop:unslop` pass on both languages. Proposed keys only; `packages/i18n` does not change in this pull request.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `action_pdf_import` | PDF importieren… | Import PDF… | menu row; the plan's "Datei wählen" is this action's file dialog; "…" because it asks for more input |
| `pdf_drop_lecture` | PDF hier ablegen: in Vorlesung {number} | Drop the PDF here: into lecture {number} | drop hint, editor |
| `pdf_drop_course` | PDF hier ablegen: neue Vorlesung | Drop the PDF here: new lecture | drop hint, Kurs |
| `pdf_drop_library` | PDF hier ablegen, dann Kurs wählen | Drop the PDF here, then choose the course | drop hint, Bibliothek |
| `pdf_choose_course_title` | In welchen Kurs? | Into which course? | chooser heading |
| `pdf_choose_course_file` | {name}, {pages} Seiten | {name}, {pages} pages | plural |
| `slide_wait_fetching` | Die Folie wird vom Heimserver geladen. | Loading the slide from the home server. | note on a slide page whose PDF is on its way |
| `slide_wait_not_on_server` | Der Heimserver hat die PDF dieser Folie nicht. Verbinde das Gerät, auf dem sie importiert wurde, mit dem Heimserver. | The home server doesn’t have this slide’s PDF. Connect the device it was imported on to the home server. | also for a spoiled copy on the server: promises nothing the server cannot give |
| `slide_wait_missing` | Die PDF dieser Folie ist nicht auf diesem Gerät. Verbinde es in den Einstellungen mit dem Heimserver. | This slide’s PDF isn’t on this device. Connect it to the home server in Settings. | no home server in reach, or none paired |
| `pdf_opening` | PDF wird geöffnet | Opening PDF | progress, before the page count is known |
| `pdf_progress` | Seite {done} von {total} | Page {done} of {total} | progress |
| `action_pdf_cancel` | Abbrechen | Cancel | existing key |
| `toast_pdf_imported` | {count} Seiten zu Vorlesung {number} hinzugefügt | {count} pages added to lecture {number} | plural; one: "1 Seite zu Vorlesung 9 hinzugefügt" |
| `action_pdf_choose` | PDF wählen… | Choose PDF… | the error card's way to another file |
| `pdf_no_text` | Die PDF enthält keinen Text. Die Suche findet darin nichts. | The PDF has no text. Search finds nothing in it. | second line of the toast |
| `action_pdf_open` | Öffnen | Open | toast action, opens the first imported page |
| `action_undo` | Rückgängig | Undo | existing key |
| `error_pdf_busy`, `error_pdf_busy_way` | Ein anderer Import läuft noch. Versuche es gleich noch einmal. | Another import is still running. Try again in a moment. | toast; the first sentence also the drop label while an import runs |
| `error_pdf_multiple` | Lege eine PDF nach der anderen ab. | Drop one PDF at a time. | |
| `error_pdf_not_pdf` | Das ist keine PDF. | That is not a PDF. | |
| `error_pdf_not_pdf_body` | Paigares importiert hier nur PDFs. | Paigares imports only PDFs here. | |
| `error_pdf_too_large` | Die PDF ist zu groß. | The PDF is too large. | heading |
| `error_pdf_too_large_size` | Die PDF hat {size}, erlaubt sind {limit}. | The PDF is {size}; the limit is {limit}. | sizes in MB |
| `error_pdf_too_large_pages` | Die PDF hat {pages} Seiten, erlaubt sind {limit}. | The PDF has {pages} pages; the limit is {limit}. | |
| `error_pdf_too_large_way` | Teile die PDF in kleinere Dateien. | Split the PDF into smaller files. | way out |
| `error_pdf_unreadable` | Paigares kann diese PDF nicht lesen. | Paigares can’t read this PDF. | heading |
| `error_pdf_unreadable_way` | Öffne sie in einem PDF-Programm und speichere sie neu. | Open it in a PDF program and save it again. | way out |
| `error_pdf_encrypted` | Die PDF ist mit einem Passwort geschützt. | The PDF is protected with a password. | heading |
| `error_pdf_encrypted_way` | Entferne den Schutz und importiere sie erneut. | Remove the protection and import it again. | way out |
| `error_pdf_save` | Paigares konnte die Seiten nicht speichern. Es wurde nichts hinzugefügt. | Paigares could not save the pages. Nothing was added. | |
| `error_pdf_save_way` | Gib Speicher frei und versuche es erneut. | Free up space and try again. | |
| `error_pdf_no_course` | Lege zuerst einen Kurs an. | Create a course first. | |
| `action_retry` | Erneut versuchen | Try again | existing key |
| `action_close` | Schließen | Close | existing key if present |

Checks: du-form; every button starts with a verb; "Vorlesung 9", never "Termin"; no middle dots; no exclamation marks; no "Bitte". The limits come from the core's error as numbers; the screen never hard-codes 256 MB or 2,000 pages (the core's import limits; the home server's `blob_max` of 512 MB in architecture §6.4 is another number).

## Registry actions

Every control comes from the action registry (ADR-0022). Frequency on this screen: M several times a minute, L every lecture, W weekly, R rarely.

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `pdf.import` | PDF importieren… / Import PDF… (from "+": PDF hinzufügen… / Insert PDF…; in its popover, once there is a second entry, PDF… / PDF…) | file-plus | Mod+O (apps) | W | menu | menu | menu | Kurs and editor, not read-only; in the editor from Test 3 in the "+" popover (content), no longer in ⋮ |
| `pdf.cancel` | Abbrechen / Cancel | x | Esc | W | context | context | context | an import runs |
| `pdf.open` | Öffnen / Open | arrow-right | – | W | toast | toast | toast | after an import |
| `pdf.undo` | Rückgängig / Undo | undo-2 | – (Mod+Z is `edit.undo`) | W | toast | toast | toast | after an import, 10 s; calls `edit.undo` |
| `pdf.retry` | Erneut versuchen / Try again | rotate-cw | – | R | context | context | context | after `import.saveFailed` |
| `pdf.other` | PDF wählen… / Choose PDF… | – | – | R | context | context | context | an error card shows and only another file helps |
| `pdf.dismiss` | Schließen / Close | x | Esc | R | context | context | context | an error card shows |
| `pdf.choose` | (the course rows) | – | Enter | W | content | content | content | chooser open |

At rest these screens show nothing of the import: Kurs keeps its 3 controls, the editor its bar, the library its controls. `pdf.import` is registered once and placed in the ⋮ menu of Kurs (menu rows 3 → 4, budget 6) and of the editor. `pdf.cancel`, `pdf.open`, `pdf.undo`, `pdf.retry` and `pdf.dismiss` live on short-lived surfaces: the progress card shows 1 control, the toast 2, the error card 1 or 2, the chooser shows Abbrechen, and its rows are list content (budget 6 per surface).

| Width class | Controls added at rest | Budget |
| --- | --- | --- |
| Compact | 0 (during an import: 1 on the card) | ≤ 8 |
| Medium | 0 | ≤ 12 |
| Expanded | 0 | ≤ 12 |
| Each context surface (card, toast, chooser) | ≤ 2 | ≤ 6 |

Gestures on this screen and their visible substitute:

| Gesture | Action | Visible substitute |
| --- | --- | --- |
| Drag a PDF onto the window | import | ⋮ › PDF importieren… (Kurs; editor until Test 3) or "+" › PDF… (editor from Test 3), then the system file dialog |

## States

Every state is captured by `tools/beauty-shots` v2 with the demo data; mock names are proposals. A state without a screenshot fails the round (cap: Praktikabilität ≤ 6).

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Menu row | ⋮ in Kurs and in the editor | `pdf-import-menu-course`, `pdf-import-menu-editor` |
| Drop hint, editor | `?mock=dragover` on the editor | `pdf-import-drop-editor` |
| Drop hint, Kurs and Bibliothek | same on the screens | `pdf-import-drop-course`, `pdf-import-drop-library` |
| Drop hint while an import runs | `pdf.import` held back, a second file held | `pdf-import-drop-busy` |
| Chooser | drop in Bibliothek, `?mock=demo` | `pdf-import-choose` |
| Progress | `?mock=pdf&latency=1500`, 12 of 30 | `pdf-import-progress` |
| Second PDF while one is imported | `pdf.import` held back, a second file | `pdf-import-busy` |
| Import and export at once | `pdf.import` held back, then an export | `pdf-import-and-export` |
| Result toast | the mock finishes | `pdf-import-done` |
| Result with no text | `?mock=pdf-notext` | `pdf-import-no-text` |
| Error, too large | `?mock=pdf-large` | `pdf-import-too-large` |
| Error, unreadable | `?mock=pdf-corrupt` | `pdf-import-unreadable` |
| Error, password | `?mock=pdf-encrypted` | `pdf-import-encrypted` |
| Error, not saved | `?mock=pdf-savefail` | `pdf-import-save-failed` |
| Error, not a PDF or several files | `?mock=pdf-notpdf` | `pdf-import-not-pdf` |
| Offline | not applicable: the import is local; the text blob follows by sync | none |
| Compact with the progress card | 412 × 915 | `pdf-import-progress-compact` |
| Dark theme | every state above in `paigares-dark` | `*-dark` |

## Acceptance criteria

1. Given the editor open in lecture 8 with 4 pages, when the student drops a 30-page landscape PDF, then the pages 5 to 34 exist after the progress card, each with the slide at the top and empty paper below it, and the toast says "30 Seiten eingefügt" (0 steps, plan flow table).
2. Given the Kurs screen, when the student drops the PDF, then a new lecture with the next number holds the 30 pages and Öffnen opens its first page. Given the library, the chooser appears first with no row active, ↓ and Enter pick a course, and the import then runs as on Kurs.
3. Given ⋮ › PDF importieren… (from Test 3 in the editor: "+" › PDF…) and a chosen file, the same import runs as for a drop; cancelling the file dialog changes nothing and returns focus to ⋮, or to "+" when the import started from "+".
4. While an import runs the student can keep writing on the open page; no stroke is delayed beyond budget row 4 (no frame over 50 ms while the pen is down), and the card does not repaint while the pen is down. Every stroke written meanwhile is saved at its pen-up as always (budget row 9), however long the file takes to copy, and keeps its page: a page that got ink during the import takes no slide.
5. Abbrechen during the import adds nothing; the import is one journal entry, so Mod+Z (`edit.undo`) and the toast's Rückgängig both undo the whole import, the pages or the new lecture going into the trash; no ink on an older page changes in any case.
6. After a crash or `kill -9` during an import, the next start shows no half-imported lecture and no orphaned pages; the notes written before are intact.
7. A 600 MB file, a 2,400-page file, a corrupt file, a password-protected file and a write failure each show their own message with what is safe and one way out; nothing is added.
8. A PDF without text shows the second toast line; a PDF with text is found by `search` once indexed.
9. With the keyboard alone, ⋮, PDF importieren…, file dialog works; the card's Abbrechen is reachable by Tab and closes with Esc; the chooser is a listbox whose active row stays in view.
10. A screen reader announces the progress card as a status ("Seite 12 von 30", at most once every 10 pages, not every page), the toast on arrival, and each error with its heading.
11. At 360, 412, 800, 1280 and 1920 px nothing scrolls sideways; the cards and the toast never cover the editor's bar or each other; targets are 48 dp on touch and pen, 40 px with a mouse only; axe finds nothing serious or critical, light and dark.
12. The webview never opens a dropped file itself, on any screen, including Einstellungen and the trash.

## Performance

Budget rows: 4 and 8 (writing and memory during an import: the import runs in a worker or the core, a 200 MB PDF stays inside row 8, plan SP-IPC-ANDROID); 5 (the drop hint, the chooser and the file dialog open within 100 ms); 9 (saving: the import is one change and one durable commit at the end); 12 (no timer or animation frame once the import is over). **A new hot path brings its measurement** (CLAUDE.md): proposal for a new row, "Import of a 30-page, 3 MB slide PDF: all pages writable ≤ 3 s on R1 desktop, nightly", to be agreed with the PDF backend (open question 3).

## Beauty round

Filled in after the round; evidence in `docs/reviews/pdf-import/<date>/`. Tier: rare, bar 8 (ADR-0036); it never blocks a release, and open findings become issues. The two menu rows in Kurs and editor are checked in those screens' own rounds.

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 23 December 2026 | 3 | rare (8) | 9 | 8 | 8 | 8 | Nein | pass (uncalibrated; rare tier, bar 8; open points become issues) | [docs/reviews/pdf-import/2026-12-23/](../reviews/pdf-import/2026-12-23/summary.md) |

## Changes to other specs

Needed in the build pull request, not made here so that this one touches only new files:

- `editor.md` carries `pdf.import` since 19 December 2026: in ⋮ until Test 3, then in "+" of the bar. While a PDF is the one thing "+" adds, "+" opens the file dialog directly (23 December 2026); "+" › PDF… in this spec means that button.
- `course.md`: one registry row `pdf.import` in the ⋮ menu and a new state "menu open" shot; the drop hint as a state. Resting controls do not change. Both are frequent screens, so their rounds re-run at bar 9 when their screenshots change.
- `library.md`: a drop hint and the chooser as states. No resting control changes.

## Skills run

Before a screen (CLAUDE.md §4): page-patterns and surfaces (no page: progress card, toast, chooser sheet; no stacked modals), ui-ux with ui-ux-passive, ui-ux-active and ui-ux-dialog, ui-compare (no UXKIN tools, so conventions only), ux-copy and unslop on the DE and EN texts. Changes: two sentences of narration cut; errors keep the pattern what happened, what is safe, one way out.

## Open questions

1. **What a drop does (decided: C, 19 December 2026).** The destination follows the place; the library asks first.
2. **Where do slides land in an old lecture (open)?** This spec appends after the last page of the open lecture. Options: append (this spec); insert after the current page; ask. Recommendation: append, because inserting shifts pages the student wrote on and the plan's slide pages are meant to be written under.
3. **Budget row for the import.** Proposal in "Performance" (30 pages, 3 MB, writable ≤ 3 s on R1). The PDF backend should measure first; the owner sets the number.
4. **Limits.** The screen shows the core's numbers. The import takes 256 MB and 2,000 pages (built); the phone's limit (200 MB test in SP-IPC-ANDROID) may be lower.
5. **Undo for an import.** Rückgängig puts the pages into the trash (30 days). Options: that; delete outright (not allowed by E1's logic: nothing here is destructive, and ink may have been written already). Recommendation: the trash.
6. **Name of the lecture.** The imported file name could become the lecture's title ("Folien VL3"). The plan gives lectures no title in Test 1. Recommendation: no title; the search finds slide text anyway. Revisit with the sheets in 0.6.
Answered in the build (20 December 2026, plan "PDF-Import, Bau"): 7. the progress counts the pages pdf.js has read (size and text of each), and Abbrechen stops the reading; while the core writes, Abbrechen takes the pages back at once. 8. pdf.js tells a protected PDF (`PasswordException`) from a broken one. 9. "Has text" comes from the text pdf.js extracts while it reads the pages. 10. Every slide takes the full width in its own aspect ratio, also a portrait page (the backend's rule).

7. **Per-page progress and cancel.** The progress card needs a progress event per page (or per few pages) and a cancel call that leaves nothing behind. Neither the plan nor the architecture names them. Ask the PDF backend; without events the card shows only "PDF wird geöffnet" and a bar that does not move.
8. **Encrypted and unreadable as separate errors.** The two messages need the backend to tell a password-protected PDF from a corrupt one. If it cannot, both fall under `import.unreadable` and the password sentence goes.
9. **A "has text" flag.** The second toast line ("Die PDF enthält keinen Text.") needs a per-import flag or count of pages with text. Without it the line goes.
10. **Layout rule for portrait pages.** The plan says portrait PDFs become plain pages; it does not say whether the page takes the PDF page's own aspect (as `meta.bg` for the 0.3 import) or A4 with the PDF scaled. The backend agent decides and this spec's "Pages made from the PDF" follows.
