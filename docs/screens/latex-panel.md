# Screen: Reinschrift-Panel (Typeset panel)

| Field | Value |
| --- | --- |
| Id | `latex-panel` |
| Milestone | Test 3 (31 December 2026), which brings reading with the model from 0.3, the views Handschrift, Beides and Reinschrift, and the Prüfliste (plan, "Releases statt großem Wurf") |
| Scope tier | v1 (plan, "Umfang": "Ansichten Handschrift, Beides, Reinschrift; Prüfliste"); owner decision 4 of 19 December 2026 gives it its form: a panel from the right |
| Spec status | built for Test 3 on the MockBackend (`packages/ui/src/components/TypesetPanel.svelte`, `TypesetBlock.svelte`); the real handlers follow with `crates/core/src/engine/typeset.rs` |
| Beauty tier | frequent (bar 9): opening the panel and correcting a reading are L (the plan's `view.menu` is L, and "ein Drittel bis die Hälfte der Formeln braucht eine Korrektur") |
| Depends on | `editor` (the Reinschrift button and the layout split); recognition (`Recognizer`, readings, corrections; ADR-0011, ADR-0014); the Typst and KaTeX preview (`packages/preview`) |

## Decision: its own spec or a section of `editor.md`?

Its own spec. The template asks for one spec per screen, and E2 of `.ux-profile.md` treats the editor's panels as Split Pane surfaces with their own rules. The panel has its own states (reading, waiting for a reader, nothing to read, errors), its own copy, its own correction flow and its own keyboard scope, and its screenshots are judged in their own round. The editor spec keeps the button, the bar and the layout split.

## Job

After a formula, a definition or at the end of a lecture, the student looks at the typeset LaTeX beside the handwriting, mostly on R1 (expanded, landscape) with the pen, or on the laptop with mouse and keyboard; when a block is read wrong, they correct it right there in two taps or with a few keystrokes. Several times per lecture (L).

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`.

- **Pattern:** Split Pane panel of the canvas exception E2 (not a page, not a modal): selecting in one pane updates the other only, arrow keys move the selection, and on compact the panel becomes a full-screen sheet. A correction is an inline edit inside the block (surfaces: one field, in place).
- **Mapping onto the plan's views** (owner decision 4):

| Plan | Here |
| --- | --- |
| Handschrift | panel closed |
| Beides | panel open beside the page, on medium below it |
| Reinschrift | panel in Vollbild |
| Zu prüfen (the plan's Prüfliste) | "7 Lesarten prüfen" in the panel's header opens the same list of uncertain blocks; Zu prüfen as its own screen (Split Pane, plan "Oberfläche") stays for the Lernen tab and the phone |
| Block-Blatt | the block expanded in place inside the panel |

- **Anatomy, expanded (from 840 dp):** the panel takes the right side under the bar, 40 % of the window and at least 360 dp; the page column keeps the rest and zooms to fit its width (the plan's "Tinte max(60 %, Breite − 360 dp)", "Reinschrift ≥ 360 dp"). A 1 px `--border` line separates them; no shadow. From top to bottom:
  1. **Header**, 56 dp, the same height as the editor's bar below which it sits: the heading "Reinschrift" (`type-h3`) over the left edge of the document's text, then at the trailing edge "7 Lesarten prüfen", only when something is uncertain (P7), and Vollbild (`maximize-2`; in Vollbild Vollbild beenden, `minimize-2`). Σ in the bar closes the panel, so the header has no Schließen from medium on.
  2. **While checking**, the same header, no second row: a back arrow ("Alle Blöcke"), the heading "Lesarten prüfen" and the count that is still open ("5 offen"), which goes down with every decision. The list holds the uncertain blocks, lowest confidence first (product spec §6.4). Identical readings are one entry with "3×", every entry names its page ("Seite 2", "Seiten 1, 3") and marks what is uncertain in it. An open entry for several places shows the handwriting of each of them that the page beside it does not mark, low enough that "Stimmt so" and the other readings stay in view; a decision counts for all, and the places stay named while the LaTeX is edited.
  3. **The document**, typeset as the PDF will be (E4): course and lecture heading with the date, then the blocks in page order, KaTeX in the panel. Uncertain tokens carry a dotted underline in the warning colour; a reading KaTeX cannot parse shows its ink crop with a solid underline; unread blocks show their ink crop, scaled down to the column where it is wider (never up, never out of the panel), and a quiet "wird gelesen" dot; slides appear as figures with their ink over them (plan, "Seiten"), as wide as the text. Text, slides and the LaTeX field share both edges at every width; the column (70 characters at most) stands in the middle of the panel with the header's text over its left edge, and an opened block grows into the margin on both sides alike. Handwritten lines that go on with one paragraph (`continues`, `docs/api/test3.md` §2) are set as one paragraph, as in the export; a line that is still ink or to check keeps its own place until it is read or confirmed, and the check list shows every line for itself. A task number stands apart from the formula behind it (`lead`), and a line of program code is set in the code font with its indentation (`code`).
- **Vollbild:** the panel covers the whole area under the bar; the page column is hidden and inert. The bar keeps Zurück, Rückgängig, Σ and ⋮; the tools that write on the page (Stift, Textmarker, Radierer, Lasso, +) go with the page, and their keys do nothing. Esc or F leaves Vollbild.
- **Medium (600–839 dp):** the panel is below the page over the whole width, 40 % of the window and at least four bars high (the plan's "Beides als Bottom Sheet"). The page keeps its width and its zoom, is never covered, and stays writable above the panel; the page indicator belongs to it. A 1 px `--border` line separates them.
- **Compact:** the panel is a full-screen sheet over the editor; its header holds the heading, "7 Lesarten prüfen" and Schließen (no Vollbild), because the bar with Σ is covered. The phone's reading mode of the plan is a separate screen (`editor.md`, open question 2).
- **Vollbild and the sheet are where the student is:** the focus moves into the panel, what is behind is inert, Esc closes the sheet (Vollbild goes back to Beides), and the focus returns to Σ, or to ⋮ on phones.
- **Linking the two panes:** tapping a block highlights its strokes on the page within 100 ms (plan, P2) and scrolls the page there if they are out of view; a reading that only changes moves the mark, never the page, and the mark goes with its block. Where the page is not beside the panel (compact, Vollbild) every open block shows its handwriting itself, above the reading; a lasso selection on the page highlights its blocks in the panel. The panel follows the page: it opens at the block of the page part in view, and after the pen is lifted and 2 s have passed, it scrolls to the block of the page part in view, unless the student scrolled the panel in the last 10 s. It never scrolls while the student scrolls it.
- **Pen rule:** while the pen is down the panel neither calls the core nor writes to the DOM. Readings that arrive meanwhile are applied at the lift, in one frame, without moving the block the student is looking at (scroll anchoring on the block in view).
- **Page share:** Beides gives the page 60 % on expanded by the plan's rule; the student chose to see both. With the panel closed the editor's shares apply.

### Correcting a reading

The plan's flow: "Lesart korrigieren: Block → Alternative, sonst Bearbeiten → Enter: 2, sonst 3 + Tippen".

1. **Tap a block:** it expands in place (no sheet, no dialog), with a 2 px accent outline. Under the reading, in this order:
   - **Stimmt so**, only for an uncertain reading: it is right as it stands. It belongs to the reading, so it stands directly under it, away from the other readings. After a decision its row stays and says "Lesart korrigiert." or "Lesart bestätigt."; the offer to correct identical readings in the course (5) stands right under it.
   - **Andere Lesarten:** up to 3 rendered alternatives, never the reading that is shown, as one framed list (`--border-strong`, 3:1) of 48 dp rows over the full width, so they read as choices also where nothing hovers (product spec §6.4: model top 5 at uncertain positions and the confusion table; only readings that can be set, because a tap saves one at once). With nothing to offer the heading goes too.
   - **LaTeX bearbeiten** and **Lesen als…** (the block type: Text, Formel, Code and so on; a menu with one tick, at the kind it has).

   At most 3 actions plus content choices (budget 6 per surface). In a paragraph of several lines the tap means the line under the pen: that line is marked in the text and on the page, and the actions below work on it. A drawing (automaton, sketch, plot, a rule) has no text to correct: only Lesen als…. A slide only marks its place on the page.

   **The place of the tap counts** (owner's wish of 24 December 2026: correct by tapping the place in the typeset text). The panel remembers the word or the sign under the tap, also inside a fraction, a sum or an index, and LaTeX bearbeiten opens with exactly that part of the source selected, so typing replaces it. In text and in `\text{…}` it is the whole word. Two taps on the same place within 500 ms go straight into the field (the visible way stays tap, then LaTeX bearbeiten); the second tap means the block of the first, whatever has moved under the finger by then, and never presses anything else. A wrong place is worse than none: a tap more than 16 px beside every sign, a key, a sign without a source of its own (the hat of `\hat`, a root, a fraction bar, a tall brace) and a formula where the place is not certain select nothing, and the caret stands at the end. In a field longer than its box the selected line is in view.
2. **Pick an alternative:** it replaces the reading at once and counts as a correction (2 taps in total). The chosen reading leaves the list, and the replaced one joins it at the end. For 600 ms after a decision, and while it is on its way to the core, the block takes no other one, and a key held down counts once: a double tap never brings the wrong reading back.
3. **LaTeX bearbeiten:** the rendered reading becomes a monospace field with the LaTeX source in the same box (no layout shift of the blocks above; the block grows below the field), as tall as its text. The block keeps its frame. The live preview under it keeps the last source that could be set; as long as none could, there is no preview and no gap. Enter or Übernehmen saves; Shift+Enter adds a line (for `align*`); Esc or Abbrechen leaves without saving. A source KaTeX cannot parse says why under the field once the typing rests for 600 ms ("In Zeile 2 fehlt eine schließende Klammer."), and the message goes as soon as it parses. Übernehmen can always be pressed; with an error or an empty field it leads to the message, with the caret at the place. Code is taken as it is, without formulas; `\$` in text is a dollar sign.

   **What is typed is not lost:** a draft belongs to its block. It survives a reading that changes elsewhere, a line that joins its paragraph, another block opened, the panel closed and the lecture left, until Übernehmen or Abbrechen ends it or the window closes. A closed block with a draft says "Änderung noch nicht gespeichert".
4. **Saved:** the block shows the corrected reading, no underline, and counts as confirmed. Rückgängig (Mod+Z, the editor's journal) takes the correction back, and the question stands again. An entry with "3×" is decided at once, in one step for all of its blocks: one press of Rückgängig takes it back.

   **In the check list a decision goes on by itself:** the decided entry closes to one line that says what was done ("Seiten 1, 2  3 Lesarten korrigiert."), the next entry that is still open opens and scrolls into view, by as little as shows all of it, and the page marks its strokes. A focus in the panel goes with it. For 600 ms the list takes no tap, so the second tap of a double tap decides nothing. After the last entry the list is closed and says "Nichts mehr zu prüfen." at its top. Rückgängig opens the entry it took the decision back from. A tap on the one line opens the entry again. All of this happens with the pen up only, and only if the student has not opened another entry meanwhile. In the document (outside the check list) the decided block stays open and nothing jumps.
5. **Same mistake elsewhere** (plan, v1: "Gleiche Fehllesungen im Kurs korrigiert ein Tipp auf einmal"): if the course has more blocks with the same wrong reading, a button right under "Lesart korrigiert." offers "Auch 4 gleiche im Kurs korrigieren", one tap, one journal step. In the check list it stands under the line of the decided entry. The offer comes into view when the panel does not show it, and like the readings it takes no tap for 600 ms after the decision. It goes when the correction is undone.

Confirming and correcting change no ink (P2). A correction whose strokes change later stays, with the hint "Handschrift seit deiner Korrektur geändert" in the check list (architecture §4.5).

### What a correction stores

Owner decision 4: corrections are saved and pair the handwriting with the corrected LaTeX. The plan's data model already does this; the panel adds nothing to it:

- A correction is synced data in the page document (`corrections`, ADR-0011): key `reading:<smallest anchor stroke id>`, payload the corrected LaTeX (`reading{text}`), the anchor `{member stroke ids, bbox, input hash at the time of the correction}`, author and time (architecture §4.5). The anchor's stroke ids point to the handwriting itself, which never changes in place; so every correction is a pair of exact strokes and corrected LaTeX, on every device, for as long as the page exists.
- Confirming an uncertain reading with "Stimmt so" stores the same kind of correction with the shown text, so a confirmed reading is a pair too, and it exports as LaTeX instead of ink from then on (CLAUDE.md: uncertain readings export as ink until the owner confirms them).
- The machine reading that was corrected stays in `readings` (model, prompt version, time) only while its region hash matches; readings without a matching region go after 30 days (plan, "Datenmodell und Speicher"). Whether the correction should also keep what it replaced is open question 1, gated on its own ADR.
- No machine overwrites a correction; re-readings land in the check list and can be undone (plan, "Erkennen und Korrigieren").

### Does recognition learn from corrections?

What the plan has:

- **v1:** the same fix for identical wrong readings in a course, in one tap (above).
- **v1.1:** "Alternativen nach eigenen Korrekturen" (plan, "Umfang"): the alternatives are re-ranked by the student's own past fixes; the fix statistics are private data (product spec §7, "Private and shared data").
- **Nothing more:** the plan does not feed corrections back into the model, neither as prompt examples nor as training data. Models change only through `models/manifest.toml`, behind the golden gates of ADR-0013, and recognition goes only through the `Recognizer` interface.

**Owner decision of 19 December 2026: few-shot after a spike.** Corrections go to the model as examples, only through the `Recognizer` interface: with each crop, the recognizer sends up to k of the student's own correction pairs from the same course (ink crop and corrected LaTeX). The number k, how the pairs are chosen and the prompt template live in `models/manifest.toml`, so a model change changes no product code. Pairs never leave the student's devices and home server.

Before it is built, the time-boxed spike SP-FEWSHOT (`docs/spikes.md`) measures on the golden set whether it improves recognition within budget row 10. It runs only when Test 3 needs it (CLAUDE.md, spike rule). Until it passes, and if it fails, the fallback applies: the plan's same fix in the course (v1) and the re-ranked alternatives (v1.1), and the model sees no correction. The panel looks the same either way; the spike changes only what the recognizer sends.

### Three concepts for medium widths (CLAUDE.md, "An open design question")

The plan opens Beides only from 840 dp and puts it into a bottom sheet on a tablet held upright; the owner wants the panel from the right.

| Concept | What happens on medium | For | Against |
| --- | --- | --- | --- |
| A, beside, page shrinks | as on expanded: 360 dp panel, the page zooms to the rest | one behaviour at every width above compact | at 600 dp the page column is 240 dp: too small to write |
| B, overlay | the panel slides over the right 360 dp of the page, no scrim; the page keeps its zoom and stays writable to the left | the page never shrinks; the panel still comes from the right as the owner wants | the panel covers the page's right edge while open |
| C, bottom sheet | the plan's 40 % bottom sheet | the page keeps its full width | contradicts "from the right"; two behaviours to learn |

Built: C (design round of 23 December 2026). B was built first: it cut every line of the page at its right edge and covered the writing. The upright tablet is where the student writes, so the page must neither shrink nor be covered; the plan's 40 % sheet below it does both.

## Behaves

Skills: `ui-ux-behaves:ui-ux` with `ui-ux-dialog` (`dialog.sidePanel`), `ui-ux-passive`, `ui-ux-active` and `ui-ux-form` for the LaTeX field.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Panel | `dialog.sidePanel` | Reinschrift, V | slides in from the right, on medium from below (200 ms, `transform`; instant with reduced motion); not modal, the page stays usable; focus stays on the button; Esc does not close it (Esc leaves Vollbild or an edit first), Σ and V do. The sheet on phones and Vollbild take the focus, make the page behind inert and give the focus back; Esc closes the sheet |
| | `page.loading` | the lecture's blocks are being assembled | the heading and block-shaped skeleton lines after 100 ms, no spinner |
| | `page.empty` | the lecture has no ink | "Noch nichts zu lesen. Schreib auf die Seite, die Reinschrift folgt." |
| | `page.ready` | blocks assembled | the document |
| | `page.error` | assembling failed | "Die Reinschrift lässt sich gerade nicht zeigen. Deine Handschrift ist sicher." with Erneut versuchen |
| Reader | `status.blocked` | reading is "Aus", or this version has no reader for the setting | one row at the top: "Handschrift lesen ist aus. Die Blöcke warten." for the first, "Kein Gerät liest deine Handschrift gerade. Die Blöcke warten." for the second, both with Einstellungen öffnen, which leads to the row "Handschrift lesen" there and focuses it; unread blocks show their ink |
| | `status.hint` | the model is not installed on this device and it would read | "Zum Lesen braucht dieses Gerät ein Modell." with "Modell laden ({size})" (`reader.download`); size from `models/manifest.toml`. When the last download ended early, the row says why (`no_model.error`: no connection, no room with the sizes, a damaged file, not writable) with Erneut versuchen, which goes on where it stopped. A device that cannot load it (no `curl`, a phone) answers `not_implemented` with the command in `instead` (`docs/api/test3.md` §3): only then the row shows the command as the core names it, says that the folder of Paigares goes behind it with `--data`, and offers "Befehl kopieren". Any other failure: "Das Modell ließ sich nicht laden. Versuche es erneut." Back in the window, the panel asks again and the row goes. On Android nothing can be installed or loaded: there `no_model`, `no_runtime` and `failing` all read "Deine Handschrift wird auf diesem Gerät nicht gelesen. Die Tinte bleibt, wie sie ist.", without a button (the platform is the user agent's, not the width of the window) |
| | `status.blocked` | the model is there, the program that runs it is not (`no_runtime`) | "Zum Lesen deiner Handschrift fehlt ein Programm." on the warning fill with its sign, and Einstellungen öffnen, which leads to the row "Handschrift lesen": only there stands what to install. The panel looks again when it opens and when the person comes back to the window, and the row goes |
| | `status.error` | the program keeps failing (`failing`, from the second time in a row) | "Deine Handschrift wird nicht gelesen, weil das Programm dafür nicht funktioniert. Den Grund nennen die Einstellungen." on the warning fill with its sign, and Erneut versuchen (`reader.retry`), which also reads the blocks that were given up on. The reason (it does not start, it ends with a code, it does not answer; never a path or a word of the notes) and what to do stand only in Einstellungen. In both rows the sign stands on the first line of the text, the button starts where the text starts, or stands beside it from about 560 px, and its border has the warning colour: the strong border has less than 3:1 on this fill |
| | `status.offline` | the home server reads and is unreachable | "Der Heimserver ist nicht erreichbar. Die Blöcke werden gelesen, sobald er antwortet." No retry button: reading resumes on its own |
| Block | `block.reading` | a job runs | the ink crop with a quiet dot; no spinner |
| | `block.uncertain` | a token below the threshold | dotted underline in the warning colour, also marked for screen readers ("unsicher") |
| | `block.parseError` | KaTeX rejects the reading | the ink crop, a solid underline (not while its LaTeX is edited: then the field says what is wrong), and in the expanded block "Diese Lesart lässt sich nicht setzen." with LaTeX bearbeiten |
| | `status.error` | "Erneut lesen" or "Lesen als…" failed | under the block: "Der Block ließ sich nicht neu lesen. Versuche es erneut.", or what the core says |
| Field | `field.invalid` | 600 ms after the last key, or Übernehmen, with a source KaTeX cannot parse | one message under the field, announced once (`role="alert"`); the field stays open, input kept, the preview shows the last good source |
| | `field.required` | Übernehmen with an empty field | "Das Feld ist leer. Schreib, was hier steht, oder brich ab." |
| | `status.error` | the correction could not be saved | under the field: "Die Korrektur ließ sich nicht speichern. Versuche es erneut." The field stays open with the text |
| | `action.success` | saved | the block shows the new reading; no toast (the result is in place) |
| | `status.unsaved` | the block or the panel closes with typed text | the text stays; the closed block says "Änderung noch nicht gespeichert" |
| Check list | `action.success` | an entry is decided | one line in its place, "Seite 2  Lesart bestätigt.", announced; the next open entry opens in view |
| | `table.empty` | the filter shows no uncertain block | "Nichts mehr zu prüfen."; the back arrow leads to all blocks |
| Re-reading | `status.conflict` | a new model re-read blocks | in the check list: "Neu gelesen mit {model}: 12 Blöcke geändert", each change with Zurücknehmen (product spec §6.5) |

Rules to check: no DOM write while the pen is down (P5); no dialog; status only where the student can act (P7); errors say what is safe and give one way out.

## Compare

Skill: `ui-design-review:ui-compare`. The UXKIN tools were not connected in this session, so no real product was opened. Conventions only: editors with a source and a preview show the preview as a resizable pane on the trailing side, with a control to maximise and a close button; maths editors with handwriting input correct by tapping the recognised expression and choosing an alternative or editing the source.

| Product | How it solves this moment | Worth taking over? |
| --- | --- | --- |
| Goodnotes | not opened | unknown |
| Notability | not opened | unknown |
| OneNote or Samsung Notes | not opened | unknown |
| Xournal++ or another open-source peer | not opened | unknown |

What Paigares does differently, and why: the handwriting stays the source and the LaTeX is derived (P2), so a correction never touches the ink; uncertain readings are marked, not hidden, and export as ink until confirmed.

## Copy

Skills: `design:ux-copy`, then `unslop:unslop` on both languages. Proposed keys only.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `typeset_title` | Reinschrift | Typeset | panel heading (glossary `view-typeset`) |
| `action_typeset_fullscreen` | Vollbild | Full screen | tooltip; shortcut F |
| `action_typeset_fullscreen_exit` | Vollbild beenden | Exit full screen | tooltip in Vollbild |
| `action_close` | Schließen | Close | existing key; the sheet on phones |
| `typeset_to_check` | {count} Lesarten prüfen | Check {count} readings | header; plural; one: "1 Lesart prüfen" |
| `action_typeset_check` | Lesarten prüfen | Check readings | heading while checking |
| `typeset_left` | {count} offen | {count} left | the readings still to decide |
| `typeset_same_readings` | {count} gleiche Lesarten | {count} identical readings | what a screen reader hears for "3×" |
| `page_number`, `typeset_on_pages` | Seite {number}, Seiten {pages} | Page {number}, Pages {pages} | where an entry stands |
| `typeset_all_blocks` | Alle Blöcke | All blocks | the back arrow while checking |
| `typeset_nothing_to_check` | Nichts mehr zu prüfen. | Nothing left to check. | |
| `typeset_empty` | Noch nichts zu lesen. Schreib auf die Seite, die Reinschrift folgt. | Nothing to read yet. Write on the page and the typeset text follows. | |
| `typeset_error` | Die Reinschrift lässt sich gerade nicht zeigen. Deine Handschrift ist sicher. | The typeset view can’t be shown right now. Your handwriting is safe. | with Erneut versuchen |
| `typeset_reader_off` | Handschrift lesen ist aus. Die Blöcke warten. | Reading your handwriting is off. The blocks are waiting. | with Einstellungen öffnen |
| `typeset_no_reader` | Kein Gerät liest deine Handschrift gerade. Die Blöcke warten. | No device is reading your handwriting right now. The blocks are waiting. | with Einstellungen öffnen |
| `action_open_settings` | Einstellungen öffnen | Open settings | |
| `typeset_model_needed` | Zum Lesen braucht dieses Gerät ein Modell. | To read, this device needs a model. | with the button |
| `action_model_download` | Modell laden ({size}) | Download model ({size}) | |
| `typeset_model_manual` | Paigares kann das Modell hier nicht selbst laden. Lade es im Terminal mit diesem Befehl und gib dahinter mit --data den Ordner von Paigares an: | Paigares can’t download the model here itself. Download it in a terminal with this command, and name the Paigares folder after it with --data: | with the command of the core; the UI knows no path (ADR-0017) |
| `typeset_program_missing` | Zum Lesen deiner Handschrift fehlt ein Programm. | A program needed to read your handwriting is missing. | with `action_open_settings` |
| `typeset_program_failing` | Deine Handschrift wird nicht gelesen, weil das Programm dafür nicht funktioniert. Den Grund nennen die Einstellungen. | Your handwriting is not being read because the program for it isn’t working. Settings give the reason. | with `action_retry` |
| `reader_no_runtime` | Zum Lesen deiner Handschrift fehlt das Programm {program}. Installiere es im PATH, dann findet Paigares es von selbst. Oder starte Paigares mit {variable} und dem Pfad dazu. | To read your handwriting, this device needs the program {program}. Install it on the PATH and Paigares finds it by itself. Or start Paigares with {variable} set to its path. | only the line in Einstellungen, the two names in the code font; `llama-server` and `PAIGARES_LLAMA_SERVER` are inputs, so "server" as a word stays the home server's |
| `reader_failing` | Deine Handschrift wird nicht gelesen: {reason}. Prüfe es oder installiere es neu. | Your handwriting is not being read: {reason}. Check it or install it again. | only the line in Einstellungen, with `action_retry` |
| `reader_not_here` | Deine Handschrift wird auf diesem Gerät nicht gelesen. Die Tinte bleibt, wie sie ist. | Your handwriting is not read on this device. The ink stays as it is. | Android, also the line in Einstellungen |
| `reader_failure_start`, `_exit`, `_answer` | Das Programm {program} lässt sich nicht starten; Das Programm {program} endet mit Code {code}; Das Programm {program} antwortet nicht | the program {program} can’t be started; the program {program} exits with code {code}; the program {program} doesn’t answer | the reason in `reader_failing`; the name and "Code 127" never break over a line |
| `action_copy_command`, `command_copied` | Befehl kopieren, Befehl kopiert | Copy command, Command copied | the button, before and after |
| `error_model_network`, `_space`, `_hash`, `_write` | as in `packages/i18n/messages` | | why the last download ended; with `action_retry` |
| `typeset_model_failed` | Das Modell ließ sich nicht laden. Versuche es erneut. | The model could not be downloaded. Try again. | |
| `block_slide` | Folie {number} | Slide {number} | the slide's name for screen readers; the number is the PDF page |
| `typeset_server_offline` | Der Heimserver ist nicht erreichbar. Die Blöcke werden gelesen, sobald er antwortet. | The home server can’t be reached. The blocks will be read once it answers. | |
| `block_reading` | wird gelesen | being read | accessible name of the dot |
| `block_uncertain` | unsicher | uncertain | screen reader text of the underline |
| `block_parse_error` | Diese Lesart lässt sich nicht setzen. | This reading can’t be typeset. | |
| `action_confirm_reading` | Stimmt so | Looks right | the shown reading is right |
| `typeset_corrected`, `typeset_accepted` | {count} Lesarten korrigiert., {count} Lesarten bestätigt. | {count} readings corrected., {count} readings confirmed. | in the place of "Stimmt so", in the line of a decided entry of the check list, and announced; one: "Lesart korrigiert." |
| `block_alternatives` | Andere Lesarten | Other readings | over the list, which never holds the reading that is shown |
| `action_accept_reading` | Übernehmen | Accept | saves the LaTeX field, nothing else |
| `block_draft` | Änderung noch nicht gespeichert | Change not saved yet | a closed block with typed text |
| `latex_error_empty` | Das Feld ist leer. Schreib, was hier steht, oder brich ab. | The field is empty. Write what is on the page, or cancel. | |
| `action_edit_latex` | LaTeX bearbeiten | Edit LaTeX | glossary allows LaTeX |
| `action_read_as` | Lesen als… | Read as… | existing term |
| `action_cancel` | Abbrechen | Cancel | existing key |
| `latex_field_label` | LaTeX dieses Blocks | LaTeX of this block | accessible name of the field |
| `error_correction_save` | Die Korrektur ließ sich nicht speichern. Versuche es erneut. | The correction could not be saved. Try again. | |
| `error_read_again` | Der Block ließ sich nicht neu lesen. Versuche es erneut. | The block could not be read again. Try again. | |
| `same_fix_offer` | Auch {count} gleiche im Kurs korrigieren | Also fix {count} identical ones in this course | one tap; plural; right under "Lesart korrigiert.", which names what is meant; one line at 412 px |
| `correction_ink_changed` | Handschrift seit deiner Korrektur geändert | Handwriting changed since your correction | in the list |
| `reread_batch` | Neu gelesen mit {model}: {count} Blöcke geändert | Re-read with {model}: {count} blocks changed | |
| `action_revert` | Zurücknehmen | Revert | per re-read change |

Checks: du-form; buttons name the action; no "OK"; no middle dots; "Lesart", never "Ergebnis"; "Reinschrift", never "TeX-Ansicht"; the KaTeX parser messages are translated, never shown raw.

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `view.typeset` | Reinschrift / Typeset | sigma | V | L | bar | bar | bar | registered in `editor.md` |
| `typeset.fullscreen` | Vollbild, Vollbild beenden / Full screen, Exit full screen | maximize-2, minimize-2 | F | L | – | header | header | panel open |
| `typeset.close` | Schließen / Close | x | – (V, Esc) | L | header | – | – | the sheet, which covers the bar |
| `typeset.check` | {count} Lesarten prüfen / Check {count} readings | chevron-left while checking | – | L | header | header | header | something uncertain, or checking |
| `block.confirm` | Stimmt so / Looks right | check | – | L | context | context | context | a block with an uncertain reading expanded |
| `block.accept` | Übernehmen / Accept | – | Enter | L | context | context | context | the field open |
| `block.alt` | (the alternatives) | – | 1–3 | L | context | context | context | a block expanded with alternatives |
| `block.edit` | LaTeX bearbeiten / Edit LaTeX | – | E | L | context | context | context | a block that is read expanded |
| `block.readAs` | Lesen als… / Read as… | – | – | W | context | context | context | a block expanded |
| `block.cancel` | Abbrechen / Cancel | – | Esc | L | context | context | context | the field open |
| `block.sameFix` | Auch {count} gleiche im Kurs… | – | – | W | context | context | context | after a correction with identical readings |
| `block.next`, `block.previous` | Nächster Block, Vorheriger Block / Next block, Previous block | – | J, K | L | palette | palette | palette | panel open; focus in the panel |
| `block.retry` | Erneut lesen / Read again | rotate-cw | – | R | context | context | context | an unreadable block expanded |
| `typeset.settings`, `typeset.reload` | Einstellungen öffnen, Erneut versuchen | – | – | R | context | context | context | the reader's row or the panel's error |
| `reader.download`, `reader.copyCommand` | Modell laden ({size}), Befehl kopieren | – | – | R | context | context | context | the reader's row without a model |
| `reader.retry` | Erneut versuchen / Try again | – | – | R | context | context | context | the reader's row while its program keeps failing, here and in Einstellungen |

Built (20 December 2026): the expanded block's actions, its alternatives and the offer of the same fix are `context` (like a toast's action, they show after a tap and are not part of the resting panel); the reader's row and the error carry one way out each, also `context`. Keys without a modifier carry their scope in the registry (`keys: ['page']`, `['panel']` or both on `Action`; `scope` already names what an action works on): 1 to 3, E, J and K act in the panel, 1, 2 and E on the page, V and F in both; `checkShortcuts` reports a key twice only where both scopes could fire.

Keyboard scope: 1–3, E, J and K (next and previous block), Enter and Esc act only while focus is in the panel outside a text field (scope `panel`, `editor.md`); inside the LaTeX field no single-letter or digit key acts as a shortcut, only Enter (save), Shift+Enter (new line) and Esc (cancel); with focus on the page, 1, 2 and E are the editor's Stift, Textmarker and Radierer (`editor.md`, "Keyboard map"). Tab moves between the header's controls and the blocks; inside the block list the arrow keys move the selection (E2).

| Width class | Controls added at rest by the panel | Budget |
| --- | --- | --- |
| Compact | 2 ("7 Lesarten prüfen", Schließen); the sheet covers the bar and makes it inert, so `restingActions` counts neither the bar nor its slot there | ≤ 8 |
| Medium, expanded | 2 ("7 Lesarten prüfen", Vollbild); the editor's bar has 9 or 10, so 11 or 12 in total; in Vollbild the bar has 4 or 5 | ≤ 12 |
| An expanded block | ≤ 3 actions plus alternatives | ≤ 6 |

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Beides, ready | demo lecture with readings, Reinschrift | `latex-panel-ready` |
| Uncertain blocks and "7 Lesarten prüfen" | demo with 7 uncertain readings | `latex-panel-uncertain` |
| Checking, with "3×" | "7 Lesarten prüfen" | `latex-panel-check` |
| An entry decided, the next one open | "3×", its first alternative | `latex-panel-check-decided` |
| Block expanded | tap an uncertain block | `latex-panel-block` |
| Lesen als… open | Lesen als… of an expanded block | `latex-panel-read-as` |
| Paragraph of two lines, one expanded | tap the second line | `latex-panel-paragraph` |
| Slides as figures | drop a PDF on the lecture, Reinschrift | `latex-panel-slides` |
| Editing LaTeX | LaTeX bearbeiten | `latex-panel-edit` |
| Parse error in the field | `?mock=latex-invalid` | `latex-panel-edit-error` |
| Same fix offered | demo with identical misreadings | `latex-panel-same-fix` |
| Vollbild | Vollbild | `latex-panel-fullscreen` |
| Vollbild, a block expanded with its handwriting | tap an uncertain block in Vollbild | `latex-panel-fullscreen-block` |
| Medium, below the page | 800 × 1280 | `latex-panel-medium` |
| Compact sheet | 412 × 915 | `latex-panel-compact` |
| Empty | blank lecture | `latex-panel-empty` |
| Loading | `latency=1500` | `latex-panel-loading` |
| No reader | `?mock=no-reader` | `latex-panel-no-reader` |
| Model needed | `?mock=no-model` | `latex-panel-model` |
| The download broke off | `?mock=model-fail`, Modell laden | `latex-panel-model-fail` |
| Model needed, the core names a command | `?mock=no-download`, Modell laden | `latex-panel-model-command` |
| Program missing | `?mock=no-runtime` | `latex-panel-no-runtime` |
| Program keeps failing | `?mock=reader-failing` | `latex-panel-reader-failing` |
| Home server offline | `?mock=reader-offline` | `latex-panel-offline` |
| Error | `?mock=typeset-fail` | `latex-panel-error` |
| Dark theme | every state above | `*-dark` |

## Acceptance criteria

1. Given the editor on 1280 × 800, when the student presses Reinschrift (or V), the panel slides in from the right beside the page, 40 % wide and at least 360 dp, the button shows pressed, and the page stays writable.
2. Vollbild hides the page column and the tools that write on it; Esc and F leave Vollbild; Σ and V close the panel, and the focus goes to Σ.
3. Tapping a block highlights its strokes on the page within 100 ms and scrolls the page to them; a lasso selection on the page highlights its blocks.
4. Correcting by alternative takes 2 taps; by LaTeX bearbeiten, Enter saves it (3 steps plus typing); the corrected block shows without underline, and Rückgängig takes the correction back. A double tap on an alternative keeps the one that was tapped.
5. A saved correction exists as `reading:<anchor>` in the page's `corrections` with the corrected text, the anchor's stroke ids and input hash, the author and the time; it syncs to the second device of Test 2 and shows there.
6. An uncertain reading exports as ink until "Stimmt so" confirms it, and as LaTeX after (Lern-PDF and LaTeX project, `export.md`).
7. While the pen is down, nothing in the panel's DOM changes, also when a reading arrives; it shows at the lift.
8. A source KaTeX cannot parse, or an empty one, keeps the field open with a translated message; nothing is saved; the text stays, also when another block is opened, a neighbouring line is confirmed, the panel closes or the lecture is left.
9. With the keyboard alone: V opens the panel, Tab reaches the first block, Enter expands it, E edits, Enter saves, Esc cancels; 1 picks the first alternative only while focus is in the panel, and 1 on the page still switches to the Stift.
10. A screen reader announces the panel as a region named "Reinschrift", uncertain tokens as "unsicher", and every saved correction once (polite), also when it says the same as the one before.
11. On 800 × 1280 and 700 × 1000 the panel is below the page over the whole width, 40 % high; the page keeps its width and stays writable above it. On 412 × 915 it is a full-screen sheet with Schließen: the focus goes in, the page and the bar behind are inert, Esc closes it, and the focus returns to ⋮.
12. With no reader, the panel shows unread blocks as ink and the row with Einstellungen öffnen; nothing is lost and the blocks are read once a reader is there.
13. With focus in the LaTeX field, typing "1", "E", "J" or "V" enters the character; no alternative is picked, no block changes, the pen does not switch and the panel does not close; only Enter, Shift+Enter and Esc act.
14. Given a line that goes on with the paragraph above it, both are one paragraph; a tap opens the line under the pen, J and K go line by line, and a line that is confirmed joins its paragraph with the focus on it.
15. A burst of `readings_changed` is one reload of the document, 0.2 s after the first event and never while the pen is down.
16. Without a model the row offers "Modell laden" with the size; a core that cannot load it names the command, which one button copies. The blocks are read once the model is there, without a restart.
17. A slide shows as a figure with the PDF page and the ink over it, also when its page is far from the view.
18. Identical readings are one entry of the check list with their number, and the open entry shows the handwriting of every place; one decision settles them all and the count in the header goes down by as many.
19. In the check list the decided entry closes to one line, the next open entry opens in view with the focus, and after the last one "Nichts mehr zu prüfen." is in view; Rückgängig opens the entry again. A double tap decides one entry. In the document the decided block stays open.
20. Tapping a word of the text or a sign of a formula and then LaTeX bearbeiten opens the field with that part of the source selected, also inside `\frac`, `\sum` and an index and behind `\$`; two taps on the place within 500 ms open it at once, also when the first one closed another block above, and decide nothing; a key, a tap beside the text and a tap on a root or a fraction bar leave the caret at the end (`e2e/tests/tap-the-place.spec.ts`, `packages/preview/src/locate.test.ts`).

## Performance

Row 5: the panel opens and a tapped block highlights its strokes within 100 ms (P2). Row 10 (reading p50 2 s, p95 4 s) belongs to recognition; the panel adds no reading work. Rows 1 and 2: the pen path stays untouched with the panel open (no DOM write while the pen is down; readings applied in one frame at the lift). Row 12: an idle panel runs no timer and no animation frame; the "follow the page" scroll is triggered by the lift, not by a timer loop.

## Beauty round

Filled in after the round; evidence in `docs/reviews/latex-panel/<date>/`. Tier: frequent, bar 9 (ADR-0036); after three failed loops the panel is blocked until the owner decides.

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 23 December 2026 | 3 | frequent (9) | 8 to 9 | 8 | 8 | 8 | Nein | pass with a written exception ([decision](../reviews/latex-panel/2026-12-23/decision.md)), uncalibrated; open points become issues | [docs/reviews/latex-panel/2026-12-23/](../reviews/latex-panel/2026-12-23/summary.md) |
| 24 December 2026 (reading program missing or failing, Android) | 2 | frequent (9) | 8 | 8 | 8 | 8 | Nein | pass with a written exception ([decision](../reviews/latex-panel/2026-12-24/decision.md)), uncalibrated; open points become issues | [docs/reviews/latex-panel/2026-12-24/](../reviews/latex-panel/2026-12-24/summary.md) |

## Skills run

Before a screen (CLAUDE.md §4): `vectorlab-ux-skills:page-patterns` (Split Pane panel under E2, not a page), `vectorlab-ux-skills:surfaces` (non-modal side panel; the correction is an inline edit in the block's box; no dialog), `ui-ux-behaves:ui-ux` with `ui-ux-dialog`, `ui-ux-passive`, `ui-ux-active` and `ui-ux-form`, `ui-design-review:ui-compare` (UXKIN not connected: conventions only), `design:ux-copy` and `unslop:unslop` on both languages (cut: a success toast after a correction, a "Gespeichert" line, a hint under the count row). Design round and code review of 23 December 2026: the texts under "Copy" with "Stimmt so", `ui-ux-form` for the field (one message, after a pause, the way to it from the button).

## Open questions

Decided on 19 December 2026: few-shot after SP-FEWSHOT (above). The rest are this spec's recommendations, taken as defaults; the owner may change them.

1. **Keep what the correction replaced (open, gated on an ADR).** Readings without a matching region go after 30 days, so later only the corrected half of a pair remains, and SP-FEWSHOT may want the wrong reading too. Storing the replaced reading's text, model and prompt version in the correction changes the corrections format of ADR-0011 and architecture §4.5; it needs its own ADR first. Until then the plan's format stays: `reading{text}` with anchor, author and time.
2. **Medium widths:** decided on 23 December 2026: below the page, 40 % high (concept C above).
3. **Remember the view per device:** the panel's state (closed, open, Vollbild) is a device setting in `prefs` (`typeset_view`). Built (plan, "Entscheidungen beim Bau", 20.12.2026): while it is "auto", a lecture opens in Handschrift, also from 840 dp; once the student opens or closes the panel, the device keeps that. Default, owner may change.
4. **No resizable divider** in this version; the 40 % width is fixed. Default, owner may change.
