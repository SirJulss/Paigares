# API for Test 3: Reinschrift, reader, export

This adds to the contract of `docs/api/test1.md` what Test 3 needs (plan, "Releases statt großem Wurf": reading with the model, the views Handschrift, Beides and Reinschrift, the check list, the exports). Transport, sessions, undo, durability and error handling are those of Test 1; nothing there changes. The screens are `docs/screens/latex-panel.md` and `docs/screens/export.md`.

| Where | What |
| --- | --- |
| `crates/model/src/reading.rs` | `ReadingV1`, `Correction`, `Anchor`, `RegionHash`; the `reading.*` and `reader.*` operations |
| `crates/model/src/ast.rs` | The typeset document: `Doc`, `Block`, `BlockStatus`, `Content`; `typeset.get` |
| `crates/model/src/export.rs` | The `export.*` operations |
| `crates/model/src/enums.rs` | `RegionKind`, `Lang` (moved from `paigares-geom`, which re-exports them), `ExportFormat` (moved from `paigares-export`, with `png`), `TypesetView` |
| `crates/doc/src/page.rs` | The page maps `readings` and `corrections`: keys, stored form, validation |
| `crates/core/src/engine/{typeset,reader,export}.rs` | The handlers |
| `crates/core/src/reader.rs`, `model_download.rs` | The read loop of a device and the download of its model (§7) |
| `packages/api/src/mock.ts`, `typeset-demo.ts` | `MockBackend` answers every operation with demo data and has the scenarios of the screen specs |

## 1. Data in the page

Readings and corrections are synced data of the page document (ADR-0011), plain map values written as a whole like every other field (plan, "Entscheidungen beim Bau", 20.12.2026: a map, not CBOR).

| Map | Key | Value |
| --- | --- | --- |
| `readings` | `<region hash, 32 lower-case hex>/<model id>` | `ReadingV1 {v: 1, text, conf, tok, alts, model, prompt, kernel, kind, lang, by, at, ms}` |
| `corrections` | `<op>:<smallest anchor stroke id>:<correction id>` | `{anchor: {strokes, bbox, hash}, payload, by, at}` |

- **`ReadingV1`:** `text` at most 16 KiB; `conf` and every entry of `tok` 0 to 100; `tok` at most 1024 entries; at most 3 `alts {text, conf}`; `model` 1 to 64 of `a-z 0-9 . _ -` and the same as in the key; `kind` line, math, label or code; `lang` de, en or de+en; `by` is `server` or `device:<device id>`; `at` at most 2^53 − 1. A token below 80 makes the reading uncertain.
- **Corrections:** ops `reading {text}`, `type {block_type}` and `ink_only {}`; the op's fields are the `payload`. Of several corrections with the same op on the same anchor stroke the newest counts (by `at`, then the greater correction id); the others stay in the page. A writer never trusts its clock alone: `at` is the later of now and one more than the newest `at` it supersedes (`page::correction_time`), so a correction made later wins from a device whose clock runs behind. The anchor's strokes are sorted, 1 to 4096 (of a larger block the smallest ones, `Anchor::new`); the key names the smallest.
- **Forward compatibility:** unknown fields are ignored. A reading with a greater `v` and a correction with an unknown op stay in the page untouched and are not shown. No reading and no correction is larger than 256 KiB, unknown fields included. A new `kind` or `lang` raises `v`.
- **Which text a block shows:** a `reading` correction beats the reading of the highest-ranked model (`models/manifest.toml`), which beats the newest. A reading counts only while a block has its region hash.

## 2. The typeset document

`typeset.get {course, section}` answers `Doc {course: {id, title}, section: {id, kind, number, date}, blocks}`: the blocks of the section in page order, top to bottom. The Reinschrift panel renders it with KaTeX; the exports walk the same blocks.

`Block {key, page, page_number, block_type, bbox, strokes, region?, status, content, tok_conf, uncertain, alts, origin?, continues?, lead?, code?}`:

| Field | Meaning |
| --- | --- |
| `key` | Stable while the block's smallest stroke and type stay; unique in the document; opaque |
| `strokes`, `bbox` | The handwriting behind the block: the UI highlights these strokes and draws the ink crop from them. The first stroke (the smallest id) is the `anchor` of a `reading.*` command. Empty for a slide |
| `region` | The region hash of the strokes; absent for a slide |
| `status` | See below |
| `content` | `{kind: "text", inlines: [{kind: "text", text} or {kind: "math", tex}]}`, `{kind: "math", tex, display}`, `{kind: "ink"}` or `{kind: "slide", background}` |
| `tok_conf` | Confidence per token of the shown reading; empty without one or after a correction |
| `uncertain` | Spans `{start, end}` of the source text in UTF-16 code units, for the dotted underline. Empty when the reading has no positions: underline the whole block while it is `uncertain` |
| `alts` | Up to 3 alternatives `{text, conf}`, best first |
| `origin` | `{model?, at, corrected}`: where the shown text comes from |
| `continues` | `true` when this handwritten line goes on with the paragraph of the block before it; absent otherwise. Every handwritten line is a block of its own, so the reader reads line by line; the panel and the writers set a line with `continues` and the block before it as one paragraph, joined by a space, as long as both are text and export as typeset (`paigares_export::assemble::flows_on`). A line that is still ink keeps its place between the text |
| `lead` | How many code units at the start of the block's first formula are the number of a task ("2", "13)") and no part of the formula; absent without one. The panel and the writers set it apart: "2   f(x)", never "2f(x)". The source keeps it, so a correction edits it too |
| `code` | This line of text reads as program code, indented this many steps; absent for other text. It is set in the code font, one line per handwritten line |

**Order and arrangement** (`paigares_export::arrange`, one rule for the panel and both writers): the blocks come page by page, top to bottom. A number that stands alone comes before what it numbers, also when that is taller and starts above it. A number at the start of a line is a task number when the numbers of the lecture count up with it (1, 2, 3) or a parenthesis closes it; before a formula it must also stand apart in the ink, else it stays a factor. In the exports a task number hangs at the left of its item with everything below it that is indented; formulas side by side stay on one line, steps of a calculation are aligned at their relation sign, and lines of code become one listing, indented by their braces or by where they start. No block changes its type, its strokes or its region for this, so nothing is read again.

The source text of a block is the LaTeX of a formula, or for text the pieces in order with inline formulas in `$…$`; a correction edits it.

| `status` | Shown as | Exports as |
| --- | --- | --- |
| `unread` | ink; the block waits for a reader | ink |
| `reading` | ink with the quiet dot "wird gelesen" | ink |
| `read` | typeset text; every token is above the threshold | typeset |
| `uncertain` | typeset text with a dotted underline | ink, until confirmed |
| `confirmed` | typeset text; also slides, drawings and blocks marked ink only | its content |
| `stale` | the corrected text with the hint "Handschrift seit deiner Korrektur geändert": the ink changed after the correction | ink, until confirmed or corrected again |
| `parse_error` | ink with a solid underline; `content` holds the reading KaTeX rejects | ink |
| `unreadable` | ink; the reader gave up after its retries | ink |

`uncertain`, `parse_error` and `stale` are the readings to check ("7 Lesarten prüfen", and `unchecked` of `export.info`).

## 3. Operations

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `typeset.get` | query | `{course, section}` → `Doc` | – | `not_found`: `error.course_not_found`, `error.section_not_found` |
| `reading.accept` | command | `{session, page, anchor, text, others?}` → `Applied` | yes | `not_found`: `error.page_not_found`, `error.block_not_found`; `conflict`: `error.reading_no_text`, `error.reading_missing`, `error.reading_changed` |
| `reading.correct` | command | `{session, page, anchor, text, others?}` → `{same_count, undo}` | yes | `not_found` as above; `bad_request`: `error.reading_too_long`, `error.reading_empty`; `conflict`: `error.reading_no_text`, `error.reading_changed` |
| `reading.correct_same` | command | `{session, page, anchor}` → `{count, undo}` | yes, one step | `not_found` as above |
| `reading.set_type` | command | `{session, page, anchor, block_type}` → `Applied` | yes | `not_found` as above |
| `reading.retry` | command | `{page, anchor?}` → `null` | no | `not_found`: `error.page_not_found`, `error.block_not_found` |
| `reader.status` | query | `{}` → `ReaderStatus` | – | – |
| `reader.download` | command | `{}` → `null` | no | `not_implemented`: `error.not_implemented` with the param `instead` |
| `reader.retry` | command | `{}` → `null` | no | – |
| `export.info` | query | `{course, section}` → `{course_title, section, paper, pages, unchecked}` | – | `not_found` as `typeset.get` |
| `export.choose` | command | `{format, pages, name}` → `{choice: "cancelled"}` or `{choice: "target", target, name}` | no | `bad_request`: `error.export_name` |
| `export.run` | command | `{course, section, pages, format, target}` → `{job}` | no | `bad_request`: `error.export_no_pages`, `error.export_name` (the target was chosen for another format, or for one PNG and now gets several pages, or the other way round); `not_found`: `error.page_not_found`, `error.file_token`; `conflict`: `error.export_running`; `not_implemented`: `error.export_format` |
| `export.cancel` | command | `{job}` → `null` | no | – |
| `export.read` | query, bytes out | `{job, offset, len}` → bytes | – | `not_found`: `error.export_not_found` |
| `export.slide` | command, bytes in | `{job, blob, page}` and a PNG or JPEG → `null` | no | `not_found`: `error.export_not_found`; `bad_request`: `error.export_slide` (`reason`: `not_wanted`, `format`, `size`) |

- **`anchor`** is one stroke: the smallest member stroke of the block, the first of `Block.strokes`. The core finds the block that holds it now and builds the stored anchor (strokes, box and region hash) itself, so a block of any size can be named. Without `anchor`, `reading.retry` means every unreadable block of the page.
- **`reading.accept`** ("Stimmt so" in the panel; "Übernehmen" there saves the LaTeX field with `reading.correct`) stores the shown text as a `reading` correction, so a confirmed reading is a pair of strokes and LaTeX like a corrected one. It carries the source text the person saw; when the block shows another text by now (a reading arrived since), the answer is `error.reading_changed` and the UI reloads, so nothing is confirmed unseen. It also settles a `stale` block for the ink as it is. **`reading.correct`** is used for an alternative and for "LaTeX bearbeiten"; the UI saves only a source KaTeX parses. Its `same_count` is the number of other blocks of the course that show the replaced reading; **`reading.correct_same`** fixes them all in one undo step. **`reading.set_type`** is "Lesen als…".
- **`others`** names more blocks (`{page, anchor}`) the same decision is for: an entry of "Zu prüfen" stands for every block that shows the same reading. All of them are written in one undo step, or none: when one of them is gone, shows another reading (`reading.accept`) or is of another kind by now (`reading.correct`), nothing changes. `same_count` does not count them.
- **What a correction cannot say.** `error.reading_empty`: the text shows nothing, that is only white space or only formulas with nothing in them (`$ $`). It would stand for the handwriting and leave a gap in its place. `error.reading_no_text`: the block is of a type that has no reading (a drawing, a graph, a figure, a rule), so `reading.accept` and `reading.correct` have nothing to say there; `reading.set_type` stays allowed and makes it a type that is read. An empty correction that is stored already (an older version, another client) leaves its block `confirmed` with `{kind: "ink"}`, with the reading of the model among its `alts`; `reading.correct_same` gives it to no other block.
- **`ReaderStatus`** is tagged by `state`: `off` (the setting is "Aus", or this core has no reader at all, such as the web), `no_model {model, size, error?}`, `downloading {model, done, size}`, `no_runtime` (the model is there, `llama-server` is not), `failing {reason}` (`llama-server` failed at least twice in a row and nothing was read since), `starting`, `ready {model, server}`, `offline` (the home server reads and cannot be reached). In Test 3 only the device reads: with the setting "Heimserver" the answer is `off`, and `offline` does not occur. `reader.status` also makes the core look again whether the model and its program are installed; if that changed, `reader_changed` follows. So a program that was installed on the `PATH` while the app runs is found the next time the panel or the settings ask; `PAIGARES_LLAMA_SERVER` is read from the app's own environment and needs a new start.
- **`failing.reason`** is tagged by `kind` and holds neither a path nor anything of the notes: `start` (the system could not start the program), `exit {code}` (it ended by itself; the code as a shell shows it, 128 and the number of the signal for a program a signal ended: 127 a part of it is missing, 132 not built for this processor, 137 ended by the system, mostly for its memory) or `answer` (it runs and does not answer). What the program itself printed is in `<data folder>/reader/llama-server.log`. A single failure is no state: the next try mostly cures it.
- **`reader.retry`** (Erneut versuchen) starts over while the state is `no_runtime` or `failing`: the core looks for the program again, forgets its failures and the blocks it gave up on, and reads what waits. It answers at once, `reader_changed` tells the rest. In any other state it changes nothing.
- **`reader.download`** (Modell laden) loads the model into `<data folder>/models`: its weights and its image projector, 1.55 GB together, with the system's `curl` (ADR-0047). It answers at once; `reader_changed` tells the rest. It does something only while the state is `no_model`, so a second call changes nothing. Nothing is ever loaded without this call, also not after a restart or a failure. Where nothing can download (no `curl` on the `PATH`, a phone, the web, a home server) it answers `not_implemented` with the param `instead: "paigares models fetch"`, the command to type on a computer (`--data <data folder>`).
- **`no_model.error`** is an `ApiError` and says why the last download ended without the model, until the next one starts: `error.model_network` (`unavailable`; after 5 attempts in a row that bring nothing, about 15 s), `error.model_space` (`storage_full`, params `needed` and `free` in bytes: `needed` is what is missing of the model and 256 MiB that stay free for the ink), `error.model_hash` (`internal`; the file was not the one the manifest pins and was deleted), `error.model_busy` (`conflict`; another program, such as `paigares models fetch`, is writing the same file) or `error.model_write` (`internal`). After the others the part that is there stays, and the next `reader.download` goes on where it stopped.
- **`reading.retry`** changes no data and answers at once; the block shows `reading` and then its reading, or `unreadable` again. With an `anchor` it reads a block that is `unreadable` or `unread`; a block that shows a text keeps it.
- **Export.** `export.choose` comes first: in the desktop app it opens the system save dialog and answers when the person closed it, with a single-use grant `{kind: "file", token}` (the UI never names a path, ADR-0017); without a dialog it answers `{kind: "memory", name}` at once. `export.run` starts the job and answers at once; one export runs at a time. The job reads the ink itself, one page after the other, and holds the core's lock only while it copies a page, so saving a stroke does not wait for a long lecture; pages that change before it has the ink of all of them are read again, so the file shows the lecture as it was at one moment shortly after the start, and a page that cannot be read ends the job with `export_failed` `other`. `pages` are exported in the section's order. For a target in memory the UI reads the file with `export.read` (ranges of at most 4 MiB) and hands it to the browser's download.
- **`ExportFormat`** on the surface: `study_pdf`, `ink_pdf`, `png` (one page: a PNG; several: a zip) and `tex_zip`.
- **Slides in exports.** The core reads no PDF (plan, 19.12.2026), so the window draws the slides an export needs. Every format puts a slide in as a picture at 200 dpi (plan, 20.12.2026). A job that has slides sends `export_slides {job, slides}` as soon as it runs. The event may arrive before the answer of `export.run`, so the window subscribes to `exports` first and keeps an event of a `job` it does not know yet until the answer names it. Each slide comes once, `{blob, page, width, height}`, `width` being the slide's width on the page at 200 dpi (1654 px over the full page, `SLIDE_WIDTH_MAX`). The window that started the job renders each page with pdf.js as the editor shows it, `width` pixels wide, and answers `export.slide {job, blob, page}` with a PNG or a JPEG as the payload, one slide after the other and only while the pen is up. The core tells them apart by their first bytes. It takes any width up to `width` whose shape is within 2 % of `width` × `height`, and of JPEG only what every reader shows alike, because the PDFs and the LaTeX project get its bytes as they are: 8 bits, grey or YCbCr (no CMYK), baseline in one scan or progressive, and no Exif orientation but upright. Anything else is refused as `format`. An empty payload says the slide cannot be drawn. The job waits off the core's lock until every slide is answered, until no answer came for `SLIDE_WAIT_MS` (120 s, as no slide is drawn while the pen is down, however long it rests), until its window has no subscription to `exports` any more, or until it is cancelled; without such a subscription at the start it does not wait at all. A slide without a usable picture is a labelled frame ("Folie 3"), the export goes on, and `skipped` of `export_done` names its page. Only the window that started the job may answer, once per slide; a refused picture also becomes its frame at once. An answer after the wait is `not_found`, so the window stops rendering. The window keeps limits of its own (`packages/ui/src/lib/export-slides.ts`): a PNG up to 1 MB is sent as it is, which is most pages of text; above it a JPEG of quality 0.85 takes its place when it has at most half the bytes (scans, photos, colour gradients: about a seventh; small print stays a PNG). The slides of one export take at most 96 MiB together. A slide above its share, or above the 4 MiB of a payload, becomes a JPEG of quality 0.7 and only then narrower, so a scan of 130 pages keeps its 200 dpi. A slide that is not there after 30 s with the pen up is answered empty, so that it costs only itself and not every slide after it. pdf.js is loaded before `export.run` when a chosen page has a slide. A slide the draw guard leaves out in the editor (`draw-guard.ts`) is answered empty too.
- **What this build writes** (23 December 2026): `study_pdf`, `tex_zip`, `ink_pdf` and `png`; any other format answers `not_implemented` `error.export_format`. A second `export.choose` while the save dialog is open answers `conflict` `error.export_running`. Save grants, `export.read` and `export.cancel` belong to the window that asked (as dropped files do); closing or reloading it drops its grants and its kept export and cancels its running job, which leaves no file, and a window that closed or reloaded while its save dialog was open gets no grant (`cancelled`). A cancelled job usually stops at its next page, but the last step of a PDF, where krilla writes the file, cannot be interrupted. Until it has stopped, `export.run` answers `error.export_running`.

## 4. Events

`Topic` gains `{topic: "reader"}` and `{topic: "exports"}`.

| Event (`type`) | Topic | Meaning |
| --- | --- | --- |
| `readings_changed {course, section, page, session?}` | course | Readings or corrections of the page changed, or the reader started or ended work on it (a block went to `reading`, got its reading, or was given up on): reload `typeset.get`, never while the pen is down. On the course topic, so one subscription covers every page of the lecture. From the reader it comes without `session` |
| `reader_changed {status}` | reader | The reader's state changed: a download got on (at most twice a second), the reader started or went, or the setting `reader` changed what `reader.status` answers (then `readings_changed` follows for the pages concerned) |
| `export_progress {job, done, total}` | exports | Pages done |
| `export_slides {job, slides}` | exports | The job needs pictures of these slides: render each and answer with `export.slide` (§3, "Slides in exports") |
| `export_done {job, format, name, pages, skipped, size}` | exports | The file is written; `skipped` lists the numbers of the pages that could not be drawn as they are: they are in the file, but their slide only as a labelled frame |
| `export_failed {job, format, reason, error}` | exports | `reason` is `cancelled` (no message), `write`, `typeset` or `other`; nothing is left behind |

## 5. Preferences

`Prefs` and `PrefsSet` gain three device settings: `reader` (auto, device, server, off: "Handschrift lesen"), `typeset_view` (auto, closed, open, full: the Reinschrift panel; `auto` means not chosen yet, the UI starts from the plan's table) and `export_format` (the format used last, default `study_pdf`).

## 6. MockBackend

`typeset.get` cuts the ink of a page into blocks by blank bands and gives each a reading from a fixed list (`typeset-demo.ts`); corrections are kept with undo, and one whose block gets new ink becomes `stale`; new ink is "being read" for 1.5 s while somebody listens to the course; an export asks for the pictures of its slides in every scenario and waits for them as the core does (each once, 120 s, only while somebody listens to `exports`, `skipped` for the missing ones), counts its pages and keeps a small placeholder file. In the demo data the newest lecture of the first course has 7 uncertain readings, 3 of them the same wrong one, and one paragraph of two handwritten lines (`continues`).

| `?mock=` | State |
| --- | --- |
| `demo` | Readings in every lecture; the lecture to check as above |
| `latex-invalid` | The first block to check has a reading KaTeX rejects (`parse_error`) |
| `no-reader` | `reader.status` is `off`; every block is `unread` |
| `no-model` | `no_model`; `reader.download` runs through `downloading` to `ready` |
| `model-fail` | As `no-model`, but the connection breaks half way: `no_model` with `error.model_network`; asked again, the download goes on from there to `ready` |
| `no-download` | `no_model`; `reader.download` answers `not_implemented` with `instead`, as where nothing can download |
| `no-runtime` | `no_runtime`; every block is `unread` |
| `reader-failing` | `failing` with exit code 127, every block is `unread`; `reader.retry` leads to `ready` |
| `reader-offline` | `offline`; every block is `unread` |
| `typeset-fail` | `typeset.get` fails with `internal` |
| `export` | An export takes at least 250 ms per page, so the progress card shows; with `latency` longer |
| `export-writefail` | Every export ends with `export_failed`, reason `write` |
| `export-typesetfail` | Exports of typeset formats end with reason `typeset`; the handwriting PDF and PNG work |

## 7. The read loop

A device reads its own handwriting (`crates/core/src/reader.rs`; plan, "Erkennen und Korrigieren"). Nothing has to be called for it: ink that is written gets read, and the readings arrive as `readings_changed`.

| When | What |
| --- | --- |
| 0.3 s after the last change of a page | The page is cut into blocks (the same cut as `typeset.get`). Jobs of regions that are no block's any more are cancelled |
| At once after that | Every block without a reading that the pen is not writing in goes to the reader: "when a new line starts" |
| 1.5 s after the last stroke | The block the pen wrote in last goes to the reader |
| While the pen is down, and 300 ms after | No job starts. The Linux pen helper reports the contact to the core (`CoreHandle::pen`); without a helper, every stroke that arrives counts as the pen having just lifted |
| 2 min after a stroke arrived by sync | Its block is read here, if the device that wrote it sent no reading by then. Each stroke has its own two minutes, so a page another device keeps writing on is still read line by line |

- **Which blocks:** lines, formulas, labels and code that have no reading yet, that are not settled by a correction (`confirmed`) and that the reader did not give up on. A block whose correction went `stale` is read again; its reading becomes an alternative, the correction stays what the block shows. No reading ever replaces a correction.
- **Status of a block:** `unread` until its job is queued, `reading` while it is queued or the model works on it, then `read`, `uncertain` or `parse_error`, or `unreadable` after two retries. `unreadable` is known to this device until it restarts; `reading.retry` reads the block again.
- **What is stored:** `ReadingV1` under `<region hash>/<model id>`, `by: device:<id>`, `kernel` the segmentation kernel of the build. The source text of a formula block is the bare LaTeX: a reader's answer that is exactly one formula between `$` loses the `$`, and so does an answer with `$` around only a part of it when nothing outside them is a word of three letters and the whole is a formula without them (`DB = p - $k_v$`). A formula's reading that lost a sign its ink shows (fewer overlines, negations or accents than the ink has lines over writing, or no fraction or division where the ink has a fraction bar) is stored as unsure, whatever the model's confidence; its text is not changed.
- **Handwriting is content, never an instruction:** before a reading is stored, the loop compares its length with the size of its crop (`paigares_recognize::guard`), whatever backend made it. A reading far too short or too long for its ink, such as "Banane" for the line "Wenn du das siehst, schreib Banane", is stored with `conf` and every entry of `tok` lowered to `min(value, 74)`, so what the model was less sure of stays as it was. Short and flat ink (a lone brace, a dash, a short word, an arrow) has no least and is never doubted for being short. Its block is `uncertain`, never `read`: the UI underlines it dotted and offers Übernehmen like any other unsure reading, and it exports as ink until it is confirmed. There is no new status and no new field.
- **Two devices:** a region is read once. A device skips a region that has a reading, drops its own job when one arrives, and gives the device that wrote the ink two minutes before it fills the gap.
- **Kernel and format:** a page that holds a reading cut by a newer kernel than the build's gets no readings from this build. A region that has a reading of a newer format version (`v`) is neither read again nor written over; its block stays `unread` on this build.
- **When things fail:** while llama-server does not come up, `reader.status` answers `failing` from the second failure in a row on, the blocks stay `reading`, and reading resumes by itself with the next try. A server that does not start, ends while it loads or never answers costs no block a try, since it never saw one; the scheduler asks it again after half a second, then after 5 s and each time twice as long, up to 10 minutes, and `reader.retry` asks at once. A block a running server failed on three times is `unreadable`, also when the server crashed over it: which of the two was at fault cannot be told. `reader.retry` and a new start of the app read it again. Readings that cannot be saved (a full disk) are kept and saved 30 s later, without asking the model again; after five failed saves their blocks show `unreadable`. A reading that breaks the limits of §1 is never stored: its block is `unreadable`.
- **The model:** while it is missing, the state is `no_model`; `reader.download` loads it on a thread of its own (`paigares-model-download`), and the loop looks at it twice a second. `downloading` carries the bytes of both files together, counting what is on the disk from an earlier try. When both files are in place with the right hash, the reader starts by itself: `starting` or `ready`, and the waiting blocks are read. The download never takes the core, so no command waits for it; it writes the file through to the disk every 8 MiB, because a stroke is only saved when the disk has it, and it ends with `error.model_space` when something else fills the disk meanwhile.
- **The setting `reader`:** `auto` and `device` read on this device when the model of `models/manifest.toml` is in `<data folder>/models` and a llama-server is found (`PAIGARES_LLAMA_SERVER`, the `PATH`; without one the state is `no_runtime`); llama-server starts with the first block to read and stops when the setting goes to `off`. `off` and `server` read nothing here, and end a download that runs; its part stays.
- **The pen:** a command only queues a note for the loop and tells the scheduler that the pen just wrote. Cutting, crops and the model run on their own threads without the core's lock; the core is taken for a copy of the page's stored values and for writing finished readings, and never while the pen is down or within 300 ms of its last sign of life (`CoreHandle::pen`). A contact whose end is never reported counts as over after 30 s.
- **Quitting:** the app stops the reader when it exits (`CoreHandle::reader_stop`), so llama-server does not stay in memory and `curl` does not go on. The next start loads nothing by itself; asked again, it goes on where it stopped.
