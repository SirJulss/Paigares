# Screen: Exportieren (Export)

| Field | Value |
| --- | --- |
| Id | `export` |
| Milestone | Test 3 (31 December 2026), which brings the Lern-PDF, the Handschrift-PDF and the LaTeX project (plan, "Releases statt großem Wurf"); the image export and the page selection are the owner's decision of 19 December 2026 |
| Scope tier | v1 (plan, "Umfang": "Lern-PDF, Handschrift-PDF, LaTeX-Projekt, Abgabe-PDF, Formel kopieren" and the new row "Export als Bild (PNG), Seitenauswahl mit Vorschaubildern") |
| Spec status | built for Test 3 on the MockBackend (`packages/ui/src/components/ExportSheet.svelte`, `ExportCard.svelte`, `lib/export.svelte.ts`); the writers follow with `crates/export` |
| Beauty tier | rare (bar 8): every action on the surface is W or R (ADR-0036); it never blocks a release, and open findings become issues |
| Depends on | `editor` (the entry in ⋮); `latex-panel` (confirmed readings decide LaTeX or ink); the export backends (`crates/export`: Typst, krilla, the LaTeX writer); the page thumbnail painter of `course` (`packages/ink/src/thumbs`) |

## Job

After a lecture, or before an exam, the student saves the lecture as a PDF or as images, to print it, to send a page to a classmate or to upload it, mostly on the laptop with mouse and keyboard or on R1 with the pen; about once a week (W). They pick the format and the pages and know where the file went.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`.

- **Pattern:** a slide-over from the trailing edge on medium and expanded, a full-screen sheet on compact (plan, "Oberfläche": "Export; Teilen: Slide-over oder Bottom Sheet"; `.ux-profile.md`). `surfaces` would route a task of more than 10 s with several choices to a page; the plan decides for the slide-over, and the task stays short: one format, the pages already selected, one button. Opened from the editor's ⋮ (owner decision 3: export stays in ⋮).
- **What it exports:** the open lecture. Course-wide export (the product spec's "one session, the course, or a selection") comes with 0.6 (open question 1).
- **Anatomy** (slide-over 480 px wide, full height under the window's top edge; modal: a scrim at the token opacity, focus trapped, Esc closes):
  1. **Header:** the heading "Vorlesung 8 exportieren" and Schließen.
  2. **Format:** a radio group of four rows, each a name and one line:
     - Lern-PDF: "Reinschrift mit Gliederung."
     - Handschrift-PDF: "Deine Tinte auf dem Papier, Folien darunter."
     - Bild (PNG): "Eine Bilddatei pro Seite."
     - LaTeX-Projekt: "ZIP mit LaTeX-Dateien für Overleaf." (built: the glossary avoids "TeX" as a word, so `main.tex` left the hint)

     Each explanation fits on one line at every width; what happens to unchecked readings stands once, in the note.

     The last format used is preselected (remembered per device); the first time it is the Lern-PDF. Abgabe-PDF appears only on an Übungsblatt (0.6), LaTeX-PDF only with a home server running `latexd` (mode a; later than Test 3).
  3. **Seiten:** at the top the checkbox "Alles exportieren" (the owner's words; tri-state: checked, mixed, empty) and to its trailing side the count "12 von 12 Seiten", both only for more than one page. Below it the page thumbnails in a grid (3 columns in the slide-over, 2 on compact), each the page's thumbnail and over it a row with its checkbox and its number, so the footer never cuts a number off; tapping the thumbnail toggles it; all pages are selected when the surface opens. Shift-click selects a range. The grid scrolls inside the surface; above 50 pages it stays one grid (thumbnails are not list rows, E3 does not apply), painted lazily as they scroll into view.
  4. **Note**, only when it matters (P7): for the Lern-PDF and the LaTeX project, and only when one of the chosen pages has unchecked readings: "3 Lesarten sind ungeprüft und erscheinen als Handschrift." (their number on the chosen pages) and in the same line Zuerst prüfen, which closes the surface and opens the Reinschrift panel filtered to the uncertain blocks (`latex-panel.md`).
  5. **Footer** (stays visible while the grid scrolls): the primary button, named for what it does: "PDF exportieren" (both PDFs), "12 Bilder exportieren" (PNG; "Bild exportieren" for one page), "LaTeX-Projekt exportieren".
- **Narrow line:** compact is a full-screen sheet with the same order; the format list stays one column; the thumbnails keep their 3 columns; the footer sits above the safe area.
- **Page share:** not applicable (a surface over the editor).

### What each format holds

| Format | Content (plan, "Export") | File |
| --- | --- | --- |
| Lern-PDF | the Reinschrift of the selected pages: headings with dates, outline as bookmarks, blocks with numbered environments, diagrams, photos, slides, placed images as figures; unread and unconfirmed blocks as vector ink; A4 (phone width after Test 3, open question 4); light set | `Theoretische Informatik, Vorlesung 8.pdf` |
| Handschrift-PDF | the ink on its paper, as vectors, highlighter and pencil included; slides and placed images underneath, slides as pictures at 200 dpi; an A4 page is one A4 page, or one page as tall as its slide when that is taller; endless pages cut into A4; light set (plan, "Exporte nutzen den hellen Satz") | `Theoretische Informatik, Vorlesung 8, Handschrift.pdf` |
| Bild (PNG) | each selected page as the Handschrift-PDF draws it: paper with its pattern, slides, images, ink, light set; 200 dpi (an A4 page is 1654 × 2339 px, taller with a taller slide; open question 3); an endless page is one image as tall as its A4 sheets together, so a page stays one file (plan, 20.12.2026) | one page: `Theoretische Informatik, Vorlesung 8, Seite 3.png`; several: one ZIP `Theoretische Informatik, Vorlesung 8, Seiten.zip` with `Seite 01.png`, `Seite 02.png` and so on |
| LaTeX-Projekt | `main.tex` and one file per lecture, figures, slides, only the packages used; compiles on Overleaf with pdfLaTeX and LuaLaTeX; unconfirmed blocks as figures of their ink | `Theoretische Informatik, Vorlesung 8, LaTeX.zip` |

Unconfirmed readings export as ink in every format until the student confirms them (CLAUDE.md, plan 13.12.2026). The file names use the course name and the kind ("Vorlesung 8"), never "Termin"; characters a file system forbids become a hyphen.

### Where the file goes

- **Desktop app (Tauri):** pressing the primary button opens the system save dialog first (dialog plugin), with the file name above and the folder used last for exports, else the Downloads folder. Only after the dialog the export runs, so the student never waits for a dialog at the end. Cancelling the dialog changes nothing and returns focus to the button.
- **Android:** the system "Speichern unter" (Storage Access Framework); waits for the Android app (plan, 15.12.2026).
- **Web UI:** the browser's download with the same name.
- **While an export runs,** a second one does not start: the surface stays open and says "Es läuft schon ein Export. Warte, bis er fertig ist." over the button.
- **After saving:** a toast "PDF gespeichert: Theoretische Informatik, Vorlesung 8.pdf" (10 s). No "Ordner öffnen": the app has no shell capability (plan, "Sicherheit"); open question 5.

### Progress

- The export runs in a worker or in the core, never on the pen path. Once the file name is chosen, the surface closes and the status card of `pdf-import.md` takes over at the bottom end of the window ("Vorlesung 8 exportieren", "Seite 4 von 12", a 4 px bar, Abbrechen; `StatusCard.svelte`, the same component as for the import, with the same width, ✕, button row and Esc; both cards stand one above the other), so the student can keep writing. The card does not repaint while the pen is down.
- **Slides** are drawn by the window, not by the core (`docs/api/test3.md` §3, "Slides in exports"): before the first page the job asks for each slide of the chosen pages once, and the window draws them one after the other with pdf.js, 1654 px wide over the full page (200 dpi), also while it is hidden. Nothing is drawn or handed over while the pen is down. A slide that cannot be drawn, that takes longer than 30 s with the pen up, or that ended the window twice before (`lib/draw-guard.ts`) becomes a labelled frame, and the message at the end names its page. Text goes over as a PNG, a scan or a photo as a JPEG where that is far smaller. All slides of one export take at most 96 MiB; a scan of up to about 130 pages keeps its 200 dpi, a longer one gets narrower.
- **Abbrechen** stops the export and removes the half-written file, and the window stops drawing slides; nothing else changes; no toast.
- Typesetting a formula that Typst rejects is not an error: it goes into the PDF as a KaTeX SVG (plan, "Erkennung, Satz und Export"), and the block joins the uncertain list.

### Three concepts for the page selection (CLAUDE.md, "An open design question")

| Concept | What it looks like | For | Against |
| --- | --- | --- | --- |
| A, thumbnails with "Alles exportieren" on top | the owner's request: a grid of page thumbnails with checkboxes, all selected, the tri-state "Alles exportieren" above | the student sees which page is which; one tap removes a page | the slide-over needs height; many pages scroll |
| B, a range field | "Seiten: 1–12" as text, like a print dialog | compact; fast with a keyboard | numbers instead of pages; not what the owner asked for |
| C, choose on the page | the export starts from a lasso or from the Seitenübersicht's own selection | no extra grid | two places to learn; no overview of the whole lecture |

Decided by the owner (19 December 2026): A. It is the spec above.

## Behaves

Skills: `ui-ux-behaves:ui-ux` with `ui-ux-dialog`, `ui-ux-form`, `ui-ux-passive` and `ui-ux-active`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Slide-over | `dialog.open` | ⋮ › Exportieren…, Mod+Shift+E | focus on the selected format; Esc and Schließen close and return focus to ⋮ |
| Slide-over | `page.empty` | the lecture has no ink, no slides and no images (also its blank page only) | no format list and no grid: "In Vorlesung {number} steht noch nichts. Schreib zuerst etwas, dann kannst du sie exportieren." and Schließen; Exportieren… stays in ⋮, so the menu does not change |
| Slide-over | `page.loading` | `export.info` or the page list is not there after 100 ms | the shape and the height of the ready surface: the heading "Exportieren", the four formats and the button, all usable, and in the place of the pages their sheets in `--skeleton`; a press on the button is kept until the pages are there |
| Thumbnails | `thumb.pending` | not painted yet | the sheet as plain paper with its edge, as in `course.md` |
| | `table.ready` | painted | thumbnails with checkboxes, all checked |
| Selection | `field.invalid` | the button with no page selected | in the footer above the button, so the thumbnails do not move: "Wähle mindestens eine Seite." The button stays enabled (no disabled submit) |
| Note | `status.warning` | unconfirmed readings on a chosen page and a format that would show them as ink | the note with Zuerst prüfen |
| Export | `action.pending` | after the save dialog | the progress card (above) |
| | `action.failed` | the button while another export runs (this window or, with the core's answer `conflict`, another one) | "Es läuft schon ein Export. Warte, bis er fertig ist." over the button; the choice stays |
| | `action.success` | file written | toast "PDF gespeichert: {name}" (or "12 Bilder gespeichert: {name}", "LaTeX-Projekt gespeichert: {name}") |
| | `import.cancel` (same behaviour) | Abbrechen | the card closes; no file remains; no toast |
| Errors | `action.failed` | writing failed (disk full, no permission) | error card: "Die Datei ließ sich nicht speichern." and "Deine Notizen sind unverändert. Wähle einen anderen Ordner oder gib Speicher frei." with Erneut versuchen (the save dialog again; the typeset result is kept for the retry) |
| | `action.failed` | typesetting failed as a whole (Typst error, 30 s limit) | "Das Lern-PDF ließ sich nicht erstellen." and "Exportiere die Seiten als Handschrift-PDF." with Als Handschrift-PDF exportieren |
| | `action.failed` | the slide of a page could not be drawn; the page is in the file with a labelled frame in the slide's place | "Die Folie auf Seite 7 fehlt im Export. Deine Handschrift ist drin." in the success toast's place (stays) |
| Offline | `status.offline` | none for these formats: they run on the device | – |

Rules to check: the export never interrupts writing (P5); the only modal is the surface the student opened; the toast never takes focus; errors say what is safe and give one way out.

## Compare

Skill: `ui-design-review:ui-compare`. The UXKIN tools were not connected in this session, so no real product was opened. Platform conventions: print and export dialogs let the user choose the format first and the pages second (a range or thumbnails with checkboxes), name the primary button after the result, and hand the file to the system save dialog. Paigares follows that order and shows thumbnails, as the owner asked.

| Product | How it solves this moment | Worth taking over? |
| --- | --- | --- |
| Goodnotes | not opened | unknown |
| Notability | not opened | unknown |
| OneNote or Samsung Notes | not opened | unknown |
| Xournal++ or another open-source peer | not opened | unknown |

## Copy

Skills: `design:ux-copy`, then `unslop:unslop` on both languages. Proposed keys only.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `action_export` | Exportieren… | Export… | ⋮ row in the editor |
| `export_title` | Vorlesung {number} exportieren | Export lecture {number} | heading; the kind from the section ("Übung 3", "Blatt 5") |
| `export_format` | Format | Format | group label |
| `export_title_loading` | Exportieren | Export | heading while the lecture loads |
| `export_study_pdf`, `export_study_pdf_hint` | Lern-PDF; Reinschrift mit Gliederung. | Study PDF; Typeset with an outline. | |
| `export_ink_pdf`, `export_ink_pdf_hint` | Handschrift-PDF; Deine Tinte auf dem Papier, Folien darunter. | Handwriting PDF; Your ink on the paper, with slides underneath. | |
| `export_png`, `export_png_hint` | Bild (PNG); Eine Bilddatei pro Seite. | Image (PNG); One image file per page. | |
| `export_latex`, `export_latex_hint` | LaTeX-Projekt; ZIP mit LaTeX-Dateien für Overleaf. | LaTeX project; ZIP with LaTeX files for Overleaf. | the glossary avoids "TeX" as a word (`main.tex`) |
| `export_pages` | Seiten | Pages | group label |
| `export_all` | Alles exportieren | Export everything | tri-state checkbox, only for more than one page |
| `export_empty` | In Vorlesung {number} steht noch nichts. Schreib zuerst etwas, dann kannst du sie exportieren. | Lecture {number} is still empty. Write something first, then you can export it. | `page.empty` |
| `export_count` | {selected} von {total} Seiten | {selected} of {total} pages | |
| `export_page` | Seite {n} | Page {n} | over each thumbnail, beside its checkbox; the checkbox's accessible name |
| `export_none_selected` | Wähle mindestens eine Seite. | Choose at least one page. | |
| `export_unchecked` | {count} Lesarten sind ungeprüft und erscheinen als Handschrift. | {count} readings are unchecked and appear as handwriting. | plural |
| `action_check_first` | Zuerst prüfen | Check first | |
| `action_export_pdf` | PDF exportieren | Export PDF | primary, both PDFs |
| `action_export_png` | {count} Bilder exportieren | Export {count} images | plural; one: "Bild exportieren" |
| `action_export_latex` | LaTeX-Projekt exportieren | Export LaTeX project | |
| `export_progress_title` | Vorlesung {number} exportieren | Exporting lecture {number} | progress card |
| `export_progress` | Seite {done} von {total} | Page {done} of {total} | reuses `pdf_progress` |
| `toast_export_pdf` | PDF gespeichert: {name} | PDF saved: {name} | |
| `toast_export_png` | {count} Bilder gespeichert: {name} | {count} images saved: {name} | plural |
| `toast_export_latex` | LaTeX-Projekt gespeichert: {name} | LaTeX project saved: {name} | |
| `error_export_running` | Es läuft schon ein Export. Warte, bis er fertig ist. | An export is already running. Wait until it is done. | over the button |
| `error_export_write` | Die Datei ließ sich nicht speichern. | The file could not be saved. | heading |
| `error_export_write_way` | Deine Notizen sind unverändert. Wähle einen anderen Ordner oder gib Speicher frei. | Your notes are unchanged. Choose another folder or free up space. | with Erneut versuchen |
| `error_export_typeset` | Das Lern-PDF ließ sich nicht erstellen. | The study PDF could not be made. | |
| `error_export_typeset_way` | Exportiere die Seiten als Handschrift-PDF. | Export the pages as a handwriting PDF. | |
| `action_export_ink_instead` | Als Handschrift-PDF exportieren | Export as handwriting PDF | |
| `error_export_page` | Die Folie auf Seite {n} fehlt im Export. Deine Handschrift ist drin. | The slide on page {n} is missing from the export. Your handwriting is in it. | plural for several slides |
| `export_file_lecture` | {course}, Vorlesung {number} | {course}, lecture {number} | file name stem; the kind follows the section |

Checks: du-form; buttons name the result ("PDF exportieren"); no "OK"; no middle dots; the kind, never "Termin".

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `export.open` | Exportieren… / Export… | file-down | Mod+Shift+E | W | menu | menu | menu | editor, from Test 3 |
| `export.format` | (the four formats) | – | arrow keys | W | content | content | content | open |
| `export.all` | Alles exportieren / Export everything | – | Mod+A in the grid | W | content | content | content | open, more than one page |
| `export.page` | Seite {n} / Page {n} | – | Space | W | row | row | row | open |
| `export.run` | PDF exportieren / … | file-down | Mod+Enter | W | content | content | content | open |
| `export.checkFirst` | Zuerst prüfen / Check first | – | – | W | content | content | content | the note shows |
| `export.close` | Schließen / Close | x | Esc | W | header | header | header | open |
| `export.cancel` | Abbrechen / Cancel | x | Esc on the card | W | context | context | context | an export runs |
| `export.retry` | Erneut versuchen / Try again | rotate-cw | – | R | context | context | context | after a write failure |

Controls on the surface: Schließen, Alles exportieren, the primary button, and Zuerst prüfen when it shows: 3 to 4; the four formats are content choices of one radio group and the thumbnails list content (both `data-place="row"`), as the Stift popover's options are. A modal surface is a context surface (≤ 6); all its actions are W and R, so the rare tier. Built (20 December 2026): each format row and "Alles exportieren" is one full-width target, its input stretched over the row.

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready, Lern-PDF | demo lecture, ⋮ › Exportieren… | `export-ready` |
| Ready, Bild (PNG), 3 pages unselected | uncheck 3 | `export-png-mixed` |
| Note about unchecked readings | demo with uncertain readings | `export-unchecked` |
| Nothing selected | uncheck Alles exportieren, press the button | `export-none` |
| Thumbnails loading | `latency=1500` | `export-loading` |
| Empty lecture | a lecture without ink, ⋮ › Exportieren… | `export-empty` |
| Progress card | `?mock=export&latency=1500` | `export-progress` |
| Second export while one runs | `export.read` held back, the button again | `export-running` |
| Saved toast | the mock finishes | `export-done` |
| Write error | `?mock=export-writefail` | `export-error-write` |
| Typeset error | `?mock=export-typesetfail` | `export-error-typeset` |
| Compact | 412 × 915 | `export-compact` |
| Dark theme | every state above | `*-dark` |

## Acceptance criteria

1. Given lecture 8 with 12 pages, ⋮ › Exportieren… opens the surface with the last format selected, all 12 thumbnails checked and "12 von 12 Seiten".
2. Unchecking page 3 sets Alles exportieren to mixed and the count to "11 von 12 Seiten"; checking Alles exportieren selects all 12 again. A lecture with one page shows neither.
3. Bild (PNG) with 3 pages selected writes one ZIP with three PNG files of 1654 × 2339 px each, light paper with its pattern, ink and images as on the page; with 1 page it writes one PNG.
4. The Handschrift-PDF of the selected pages contains exactly those pages in order, with slides and placed images under the ink. The core gets one picture per slide of the chosen pages, in order, 1654 px wide over the full page; a slide without a picture is a frame, and the message names its page.
5. An unconfirmed reading appears as ink in the Lern-PDF and the LaTeX project; after Übernehmen in the panel it appears as LaTeX.
6. The save dialog comes before the export; cancelling it writes nothing and returns focus to the button.
7. While an export runs, the student writes on the page; no frame on the pen path exceeds budget row 4, the card does not repaint while the pen is down, and no slide is drawn or handed over then.
8. Abbrechen leaves no file behind. A write failure, a typeset failure and an undrawable page each show their message with what is safe and one way out; the notes are untouched.
9. With the keyboard alone: Mod+Shift+E opens, arrow keys pick the format, Tab reaches Alles exportieren and the grid, arrow keys move in the grid, Space toggles, Mod+Enter exports, Esc closes and returns focus to ⋮.
10. A screen reader announces the count when it changes (polite), each thumbnail as "Seite 3, ausgewählt", and the saved toast.
11. At 360, 412, 800, 1280 and 1920 px nothing scrolls sideways; targets are 48 dp on touch and pen, 40 px with a mouse only; axe finds nothing serious or critical, light and dark.

## Performance

Row 5: the surface opens within 100 ms; the thumbnails come from the course's thumbnail cache and paint lazily. Rows 1, 2 and 4: an export never touches the pen path. A new hot path brings its measurement: proposal for a nightly row "Handschrift-PDF of 30 pages ≤ 3 s, PNG of 30 pages at 200 dpi ≤ 6 s on R1", to be set by the owner after the first measurement (the Lern-PDF already has SP-PDF: 30 pages ≤ 3 s desktop).

## Beauty round

Filled in after the round; evidence in `docs/reviews/export/<date>/`. Tier: rare, bar 8 (ADR-0036).

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 23 December 2026 | 3 | rare (8) | 8 | 8 | 8 | 8 | Nein | pass (uncalibrated; rare tier, bar 8; open points become issues) | [docs/reviews/export/2026-12-23/](../reviews/export/2026-12-23/summary.md) |

## Skills run

Before a screen (CLAUDE.md §4): `vectorlab-ux-skills:page-patterns` and `vectorlab-ux-skills:surfaces` (slide-over by the plan, although `surfaces` would route a longer task to a page; one modal, nothing stacked), `ui-ux-behaves:ui-ux` with `ui-ux-dialog`, `ui-ux-form`, `ui-ux-passive` and `ui-ux-active`, `ui-design-review:ui-compare` (UXKIN not connected: conventions only), `design:ux-copy` and `unslop:unslop` on both languages (cut: a summary line above the button, "Fertig" in the toast; kept the owner's "Alles exportieren").

## Open questions

Decided on 19 December 2026: the owner took this spec's recommendations as defaults. Each stays "default, owner may change"; none is asked again.

1. **Course-wide export** comes with 0.6, from the Kurs screen's ⋮, when the Abgabe-PDF brings the sheets. Default, owner may change.
2. **Wording of the select-all checkbox:** "Alles exportieren", the owner's words (plan, 19 December 2026). The design round of 23 December 2026 proposed "Alle Seiten", because the heading and the button already say "exportieren"; the owner's words stay unless the owner changes them.
3. **PNG resolution:** 200 dpi (an A4 page at 1654 × 2339 px, about 0.3 to 1 MB), no choice on the surface. Default, owner may change.
4. **Lern-PDF in phone width** comes after Test 3, as one option row that appears only for the Lern-PDF. Default, owner may change.
5. **No "Ordner öffnen"** after saving: it needs Tauri's opener plugin, which the plan's capabilities do not have. Default, owner may change.
