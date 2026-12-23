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
| Beides | panel open beside the page |
| Reinschrift | panel in Vollbild |
| Zu prüfen (the plan's Prüfliste) | the count row at the top of the panel opens the same list of uncertain blocks; Zu prüfen as its own screen (Split Pane, plan "Oberfläche") stays for the Lernen tab and the phone |
| Block-Blatt | the block expanded in place inside the panel |

- **Anatomy, expanded (from 840 dp):** the panel takes the right side under the bar, 40 % of the window and at least 360 dp; the page column keeps the rest and zooms to fit its width (the plan's "Tinte max(60 %, Breite − 360 dp)", "Reinschrift ≥ 360 dp"). A 1 px `--border` line separates them; no shadow. From top to bottom:
  1. **Header**, 56 dp, the same height as the editor's bar below which it sits: the heading "Reinschrift" (`type-h3`), then at the trailing edge Vollbild (`maximize-2`; in Vollbild Vollbild beenden, `minimize-2`) and Schließen (`x`).
  2. **Count row**, only when something is uncertain: "7 Lesarten prüfen" as a list row with a chevron; it filters the panel to the uncertain blocks, lowest confidence first (product spec §6.4), with "Alle Blöcke" as the way back in the same row. Absent when nothing is uncertain (P7).
  3. **The document**, typeset as the PDF will be (E4): course and lecture heading with the date, then the blocks in page order, KaTeX in the panel. Uncertain tokens carry a dotted underline in the warning colour; a reading KaTeX cannot parse shows its ink crop with a solid underline; unread blocks show their ink crop and a quiet "wird gelesen" dot; slides appear as figures with their ink over them (plan, "Seiten"). Handwritten lines that go on with one paragraph (`continues`, `docs/api/test3.md` §2) are set as one paragraph, as in the export; a line that is still ink or to check keeps its own place until it is read or confirmed, and the check list shows every line for itself.
- **Vollbild:** the panel covers the whole area under the bar; the page column is hidden, the bar stays as it is. Tapping a writing tool or "+" in the bar (Stift, Textmarker, Radierer, Lasso, +) leaves Vollbild for Beides with that tool, so the bar never holds a control that does nothing. Esc or F leaves Vollbild.
- **Medium (720–839 dp):** see "Three concepts for medium" below; the panel slides over the right 360 dp of the page without a scrim (default, owner may change), the page keeps its zoom and stays writable to the left of it: 360 to 479 dp of the page stay visible. **Below 720 dp** (narrow medium windows) the panel is the full-screen sheet of compact, because less than 360 dp of visible page is too little to write beside.
- **Compact:** the panel is a full-screen sheet over the editor; its header holds the heading and Schließen (no Vollbild). The phone's reading mode of the plan is a separate screen (`editor.md`, open question 2).
- **Linking the two panes:** tapping a block highlights its strokes on the page within 100 ms (plan, P2) and scrolls the page there if they are out of view; a lasso selection on the page highlights its blocks in the panel. The panel follows the page: after the pen is lifted and 2 s have passed, it scrolls to the block of the page part in view, unless the student scrolled the panel in the last 10 s. It never scrolls while the student scrolls it.
- **Pen rule:** while the pen is down the panel neither calls the core nor writes to the DOM. Readings that arrive meanwhile are applied at the lift, in one frame, without moving the block the student is looking at (scroll anchoring on the block in view).
- **Page share:** Beides gives the page 60 % on expanded by the plan's rule; the student chose to see both. With the panel closed the editor's shares apply.

### Correcting a reading

The plan's flow: "Lesart korrigieren: Block → Alternative, sonst Bearbeiten → Enter: 2, sonst 3 + Tippen".

1. **Tap a block:** it expands in place (no sheet, no dialog), with a 2 px accent outline. Inside, under the rendered reading: up to 3 alternatives as rendered 48 dp chips (product spec §6.4: model top 5 at uncertain positions and the confusion table; only readings that can be set, because a tap saves one at once), then the actions Übernehmen (only for an uncertain reading: confirms it as it is), LaTeX bearbeiten, Lesen als… (the block type: Text, Formel, Code and so on). At most 3 actions plus content choices (budget 6 per surface). In a paragraph of several lines the tap means the line under the pen: that line is marked in the text and on the page, and the actions below work on it. A slide only marks its place on the page; it has nothing to correct.
2. **Pick an alternative:** it replaces the reading at once and counts as a correction (2 taps in total).
3. **LaTeX bearbeiten:** the rendered reading becomes a monospace field with the LaTeX source in the same box (no layout shift of the blocks above; the block grows below the field), with the live KaTeX preview under it as the student types. Enter or Übernehmen saves; Shift+Enter adds a line (for `align*`); Esc or Abbrechen leaves without saving. A source KaTeX cannot parse keeps the field open and shows the parser's message under it in the student's language ("In Zeile 2 fehlt eine schließende Klammer."); nothing is saved until it parses.
4. **Saved:** the block shows the corrected reading, no underline, and counts as confirmed. Rückgängig (Mod+Z, the editor's journal) takes the correction back.
5. **Same mistake elsewhere** (plan, v1: "Gleiche Fehllesungen im Kurs korrigiert ein Tipp auf einmal"): if the course has more blocks with the same wrong reading, a row under the saved block offers "Auch die 4 gleichen Lesarten im Kurs korrigieren", one tap, one journal step.

Confirming and correcting change no ink (P2). A correction whose strokes change later stays, with the hint "Handschrift seit deiner Korrektur geändert" in the count row's list (architecture §4.5).

### What a correction stores

Owner decision 4: corrections are saved and pair the handwriting with the corrected LaTeX. The plan's data model already does this; the panel adds nothing to it:

- A correction is synced data in the page document (`corrections`, ADR-0011): key `reading:<smallest anchor stroke id>`, payload the corrected LaTeX (`reading{text}`), the anchor `{member stroke ids, bbox, input hash at the time of the correction}`, author and time (architecture §4.5). The anchor's stroke ids point to the handwriting itself, which never changes in place; so every correction is a pair of exact strokes and corrected LaTeX, on every device, for as long as the page exists.
- Confirming an uncertain reading with Übernehmen stores the same kind of correction with the shown text, so a confirmed reading is a pair too, and it exports as LaTeX instead of ink from then on (CLAUDE.md: uncertain readings export as ink until the owner confirms them).
- The machine reading that was corrected stays in `readings` (model, prompt version, time) only while its region hash matches; readings without a matching region go after 30 days (plan, "Datenmodell und Speicher"). Whether the correction should also keep what it replaced is open question 1, gated on its own ADR.
- No machine overwrites a correction; re-readings land in the count row's list and can be undone (plan, "Erkennen und Korrigieren").

### Does recognition learn from corrections?

What the plan has:

- **v1:** the same fix for identical wrong readings in a course, in one tap (above).
- **v1.1:** "Alternativen nach eigenen Korrekturen" (plan, "Umfang"): the alternative chips are re-ranked by the student's own past fixes; the fix statistics are private data (product spec §7, "Private and shared data").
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

Spec: B (default, owner may change). The upright tablet is where the student writes, so the page must not shrink, and the panel is closed with one tap when the right edge is needed.

## Behaves

Skills: `ui-ux-behaves:ui-ux` with `ui-ux-dialog` (`dialog.sidePanel`), `ui-ux-passive`, `ui-ux-active` and `ui-ux-form` for the LaTeX field.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Panel | `dialog.sidePanel` | Reinschrift, V | slides in from the right (200 ms, `transform`; instant with reduced motion); not modal, the page stays usable; focus stays on the button; Esc does not close it (Esc leaves Vollbild or an edit first), Schließen and V do |
| | `page.loading` | the lecture's blocks are being assembled | the heading and block-shaped skeleton lines after 100 ms, no spinner |
| | `page.empty` | the lecture has no ink | "Noch nichts zu lesen. Schreib auf die Seite, die Reinschrift folgt." |
| | `page.ready` | blocks assembled | the document |
| | `page.error` | assembling failed | "Die Reinschrift lässt sich gerade nicht zeigen. Deine Handschrift ist sicher." with Erneut versuchen |
| Reader | `status.blocked` | no reader on "Automatisch", or reading is "Aus" | one row at the top: "Kein Gerät liest deine Handschrift gerade. Die Blöcke warten." with Einstellungen öffnen (Einstellungen › Handschrift lesen); unread blocks show their ink |
| | `status.hint` | the model is not installed on this device and it would read | "Zum Lesen braucht dieses Gerät ein Modell ({size}). Lade es im Terminal mit diesem Befehl:" and the command, which can be selected; no button, because the core does not download the model itself in Test 3 (`docs/api/test3.md` §3). Back in the window, the panel asks again and the row goes; size from `models/manifest.toml` |
| | `status.offline` | the home server reads and is unreachable | "Der Heimserver ist nicht erreichbar. Die Blöcke werden gelesen, sobald er antwortet." No retry button: reading resumes on its own |
| Block | `block.reading` | a job runs | the ink crop with a quiet dot; no spinner |
| | `block.uncertain` | a token below the threshold | dotted underline in the warning colour, also marked for screen readers ("unsicher") |
| | `block.parseError` | KaTeX rejects the reading | the ink crop, a solid underline, and in the expanded block "Diese Lesart lässt sich nicht setzen." with LaTeX bearbeiten |
| Field | `field.invalid` | Enter with a source KaTeX cannot parse | the parser's message under the field; the field stays open, input kept |
| | `status.error` | the correction could not be saved | under the field: "Die Korrektur ließ sich nicht speichern. Versuche es erneut." The field stays open with the text |
| | `action.success` | saved | the block shows the new reading; no toast (the result is in place) |
| Count row | `table.empty` | the filter shows no uncertain block | "Nichts mehr zu prüfen." and the row switches back to Alle Blöcke |
| Re-reading | `status.conflict` | a new model re-read blocks | in the count row's list: "Neu gelesen mit {model}: 12 Blöcke geändert", each change with Zurücknehmen (product spec §6.5) |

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
| `action_close` | Schließen | Close | existing key |
| `typeset_to_check` | {count} Lesarten prüfen | Check {count} readings | count row; plural; one: "1 Lesart prüfen" |
| `typeset_all_blocks` | Alle Blöcke | All blocks | way back from the filter |
| `typeset_nothing_to_check` | Nichts mehr zu prüfen. | Nothing left to check. | |
| `typeset_empty` | Noch nichts zu lesen. Schreib auf die Seite, die Reinschrift folgt. | Nothing to read yet. Write on the page and the typeset text follows. | |
| `typeset_error` | Die Reinschrift lässt sich gerade nicht zeigen. Deine Handschrift ist sicher. | The typeset view can’t be shown right now. Your handwriting is safe. | with Erneut versuchen |
| `typeset_no_reader` | Kein Gerät liest deine Handschrift gerade. Die Blöcke warten. | No device is reading your handwriting right now. The blocks are waiting. | with Einstellungen öffnen |
| `action_open_settings` | Einstellungen öffnen | Open settings | |
| `typeset_model_needed` | Zum Lesen braucht dieses Gerät ein Modell ({size}). Lade es im Terminal mit diesem Befehl: | To read, this device needs a model ({size}). Download it in a terminal with this command: | with the command |
| `typeset_model_command` | paigares models fetch --data <Datenordner> | paigares models fetch --data <data folder> | the UI knows no path (ADR-0017), so the folder is a placeholder |
| `block_slide` | Folie {number} | Slide {number} | the slide's name for screen readers; the number is the PDF page |
| `typeset_server_offline` | Der Heimserver ist nicht erreichbar. Die Blöcke werden gelesen, sobald er antwortet. | The home server can’t be reached. The blocks will be read once it answers. | |
| `block_reading` | wird gelesen | being read | accessible name of the dot |
| `block_uncertain` | unsicher | uncertain | screen reader text of the underline |
| `block_parse_error` | Diese Lesart lässt sich nicht setzen. | This reading can’t be typeset. | |
| `action_accept` | Übernehmen | Accept | confirms an uncertain reading, saves an edit |
| `action_edit_latex` | LaTeX bearbeiten | Edit LaTeX | glossary allows LaTeX |
| `action_read_as` | Lesen als… | Read as… | existing term |
| `action_cancel` | Abbrechen | Cancel | existing key |
| `latex_field_label` | LaTeX dieses Blocks | LaTeX of this block | accessible name of the field |
| `error_correction_save` | Die Korrektur ließ sich nicht speichern. Versuche es erneut. | The correction could not be saved. Try again. | |
| `same_fix_offer` | Auch die {count} gleichen Lesarten im Kurs korrigieren | Also fix the {count} identical readings in this course | one tap; plural |
| `correction_ink_changed` | Handschrift seit deiner Korrektur geändert | Handwriting changed since your correction | in the list |
| `reread_batch` | Neu gelesen mit {model}: {count} Blöcke geändert | Re-read with {model}: {count} blocks changed | |
| `action_revert` | Zurücknehmen | Revert | per re-read change |

Checks: du-form; buttons name the action; no "OK"; no middle dots; "Lesart", never "Ergebnis"; "Reinschrift", never "TeX-Ansicht"; the KaTeX parser messages are translated, never shown raw.

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `view.typeset` | Reinschrift / Typeset | sigma | V | L | bar | bar | bar | registered in `editor.md` |
| `typeset.fullscreen` | Vollbild, Vollbild beenden / Full screen, Exit full screen | maximize-2, minimize-2 | F | L | – | header | header | panel open |
| `typeset.close` | Schließen / Close | x | – (V) | L | header | header | header | panel open |
| `typeset.check` | {count} Lesarten prüfen / Check {count} readings | – | – | L | row | row | row | something uncertain |
| `block.accept` | Übernehmen / Accept | check | Enter | L | context | context | context | a block expanded, uncertain or edited |
| `block.alt` | (the alternatives) | – | 1–3 | L | context | context | context | a block expanded with alternatives |
| `block.edit` | LaTeX bearbeiten / Edit LaTeX | – | E | L | context | context | context | a block expanded |
| `block.readAs` | Lesen als… / Read as… | – | – | W | context | context | context | a block expanded |
| `block.cancel` | Abbrechen / Cancel | – | Esc | L | context | context | context | the field open |
| `block.sameFix` | Auch die {count} gleichen Lesarten… | – | – | W | context | context | context | after a correction with identical readings |
| `block.next`, `block.previous` | Nächster Block, Vorheriger Block / Next block, Previous block | – | J, K | L | palette | palette | palette | panel open; focus in the panel |
| `block.retry` | Erneut lesen / Read again | rotate-cw | – | R | context | context | context | an unreadable block expanded |
| `typeset.settings`, `typeset.reload` | Einstellungen öffnen, Erneut versuchen | – | – | R | context | context | context | the reader's row or the panel's error |

Built (20 December 2026): the expanded block's actions, its alternatives and the offer of the same fix are `context` (like a toast's action, they show after a tap and are not part of the resting panel); the reader's row and the error carry one way out each, also `context` (a missing model names a command instead of a button). Keys without a modifier carry their scope in the registry (`keys: ['page']`, `['panel']` or both on `Action`; `scope` already names what an action works on): 1 to 3, E, J and K act in the panel, 1, 2 and E on the page, V and F in both; `checkShortcuts` reports a key twice only where both scopes could fire.

Keyboard scope: 1–3, E, J and K (next and previous block), Enter and Esc act only while focus is in the panel outside a text field (scope `panel`, `editor.md`); inside the LaTeX field no single-letter or digit key acts as a shortcut, only Enter (save), Shift+Enter (new line) and Esc (cancel); with focus on the page, 1, 2 and E are the editor's Stift, Textmarker and Radierer (`editor.md`, "Keyboard map"). Tab moves between header controls, the count row and the blocks; inside the block list the arrow keys move the selection (E2).

| Width class | Controls added at rest by the panel | Budget |
| --- | --- | --- |
| Compact | 1 (Schließen; the bar is covered by the sheet) | ≤ 8 |
| Medium, expanded | 2 (Vollbild, Schließen); the editor's bar has 9 or 10, so 11 or 12 in total | ≤ 12 |
| An expanded block | ≤ 3 actions plus alternatives | ≤ 6 |

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Beides, ready | demo lecture with readings, Reinschrift | `latex-panel-ready` |
| Uncertain blocks and the count row | demo with 7 uncertain readings | `latex-panel-uncertain` |
| Filtered to uncertain | the count row | `latex-panel-check` |
| Block expanded | tap an uncertain block | `latex-panel-block` |
| Paragraph of two lines, one expanded | tap the second line | `latex-panel-paragraph` |
| Slides as figures | drop a PDF on the lecture, Reinschrift | `latex-panel-slides` |
| Editing LaTeX | LaTeX bearbeiten | `latex-panel-edit` |
| Parse error in the field | `?mock=latex-invalid` | `latex-panel-edit-error` |
| Same fix offered | demo with identical misreadings | `latex-panel-same-fix` |
| Vollbild | Vollbild | `latex-panel-fullscreen` |
| Medium overlay | 800 × 1280 | `latex-panel-medium` |
| Compact sheet | 412 × 915 | `latex-panel-compact` |
| Empty | blank lecture | `latex-panel-empty` |
| Loading | `latency=1500` | `latex-panel-loading` |
| No reader | `?mock=no-reader` | `latex-panel-no-reader` |
| Model needed | `?mock=no-model` | `latex-panel-model` |
| Home server offline | `?mock=reader-offline` | `latex-panel-offline` |
| Error | `?mock=typeset-fail` | `latex-panel-error` |
| Dark theme | every state above | `*-dark` |

## Acceptance criteria

1. Given the editor on 1280 × 800, when the student presses Reinschrift (or V), the panel slides in from the right beside the page, 40 % wide and at least 360 dp, the button shows pressed, and the page stays writable.
2. Vollbild hides the page column; tapping Stift in the bar returns to Beides with the Stift active; Esc and F leave Vollbild; Schließen and V close the panel.
3. Tapping a block highlights its strokes on the page within 100 ms and scrolls the page to them; a lasso selection on the page highlights its blocks.
4. Correcting by alternative takes 2 taps; by LaTeX bearbeiten, Enter saves it (3 steps plus typing); the corrected block shows without underline, and Rückgängig takes the correction back.
5. A saved correction exists as `reading:<anchor>` in the page's `corrections` with the corrected text, the anchor's stroke ids and input hash, the author and the time; it syncs to the second device of Test 2 and shows there.
6. An uncertain reading exports as ink until Übernehmen confirms it, and as LaTeX after (Lern-PDF and LaTeX project, `export.md`).
7. While the pen is down, nothing in the panel's DOM changes, also when a reading arrives; it shows at the lift.
8. A source KaTeX cannot parse keeps the field open with a translated message; nothing is saved; the text stays.
9. With the keyboard alone: V opens the panel, Tab reaches the first block, Enter expands it, E edits, Enter saves, Esc cancels; 1 picks the first alternative only while focus is in the panel, and 1 on the page still switches to the Stift.
10. A screen reader announces the panel as a region named "Reinschrift", uncertain tokens as "unsicher", and a saved correction once (polite).
11. On 800 × 1280 the panel overlays the right 360 dp without a scrim, the page keeps its zoom and 440 dp of it stay visible; at 700 × 1000 the panel is the full-screen sheet; on 412 × 915 it is a full-screen sheet with Schließen only.
12. With no reader, the panel shows unread blocks as ink and the row with Einstellungen öffnen; nothing is lost and the blocks are read once a reader is there.
13. With focus in the LaTeX field, typing "1", "E", "J" or "V" enters the character; no alternative is picked, no block changes, the pen does not switch and the panel does not close; only Enter, Shift+Enter and Esc act.
14. Given a line that goes on with the paragraph above it, both are one paragraph; a tap opens the line under the pen, J and K go line by line, and a line that is confirmed joins its paragraph with the focus on it.
15. A burst of `readings_changed` is one reload of the document, 0.2 s after the first event and never while the pen is down.
16. Without a model the row names the size and the command and has no button; the blocks are read once the model is there, without a restart.
17. A slide shows as a figure with the PDF page and the ink over it, also when its page is far from the view.

## Performance

Row 5: the panel opens and a tapped block highlights its strokes within 100 ms (P2). Row 10 (reading p50 2 s, p95 4 s) belongs to recognition; the panel adds no reading work. Rows 1 and 2: the pen path stays untouched with the panel open (no DOM write while the pen is down; readings applied in one frame at the lift). Row 12: an idle panel runs no timer and no animation frame; the "follow the page" scroll is triggered by the lift, not by a timer loop.

## Beauty round

Filled in after the round; evidence in `docs/reviews/latex-panel/<date>/`. Tier: frequent, bar 9 (ADR-0036); after three failed loops the panel is blocked until the owner decides.

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | 1 | frequent (9) | | | | | | | |

## Skills run

Before a screen (CLAUDE.md §4): `vectorlab-ux-skills:page-patterns` (Split Pane panel under E2, not a page), `vectorlab-ux-skills:surfaces` (non-modal side panel; the correction is an inline edit in the block's box; no dialog), `ui-ux-behaves:ui-ux` with `ui-ux-dialog`, `ui-ux-passive`, `ui-ux-active` and `ui-ux-form`, `ui-design-review:ui-compare` (UXKIN not connected: conventions only), `design:ux-copy` and `unslop:unslop` on both languages (cut: a success toast after a correction, a "Gespeichert" line, a hint under the count row).

## Open questions

Decided on 19 December 2026: few-shot after SP-FEWSHOT (above). The rest are this spec's recommendations, taken as defaults; the owner may change them.

1. **Keep what the correction replaced (open, gated on an ADR).** Readings without a matching region go after 30 days, so later only the corrected half of a pair remains, and SP-FEWSHOT may want the wrong reading too. Storing the replaced reading's text, model and prompt version in the correction changes the corrections format of ADR-0011 and architecture §4.5; it needs its own ADR first. Until then the plan's format stays: `reading{text}` with anchor, author and time.
2. **Medium widths:** from 720 dp the panel overlays the right 360 dp of the page (concept B above), below 720 dp it is the sheet. Default, owner may change.
3. **Remember the view per device:** the panel's state (closed, open, Vollbild) is a device setting in `prefs` (`typeset_view`). Built (plan, "Entscheidungen beim Bau", 20.12.2026): while it is "auto", a lecture opens in Handschrift, also from 840 dp; once the student opens or closes the panel, the device keeps that. Default, owner may change.
4. **No resizable divider** in this version; the 40 % width is fixed. Default, owner may change.
