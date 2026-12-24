# API for Test 1: UI ⇄ core

This is the contract between the Svelte UI and the Rust core for Test 1 (plan, "Releases statt großem Wurf": write and save reliably on Linux). The core, the ink engine, the screens and the Linux pen helper are built against it in parallel.

| Where | What |
| --- | --- |
| `crates/model/src/ops.rs` | Types and the `api!` list: every command, query and event |
| `crates/model/src/wire.rs` | Call frame and ink batch v1 (Rust) |
| `packages/api/src/generated/` | TypeScript from the Rust types (`cargo xtask codegen`) |
| `packages/api/src/{wire,id}.ts` | Call frame, ink batch, ids (TypeScript) |
| `packages/api/src/tauri.ts`, `mock.ts`, `demo.ts` | `TauriBackend`, `MockBackend` and its demo data |
| `packages/ink/src/input/source.ts` | `InputSource`: pen samples for the ink engine |
| `docs/api/test1-vectors.json` | Shared test vectors; both languages test against them |

Everything here is Test 1 only. Sync, server, Android, PDFs, search, recognition, Reinschrift, export, photos, cards and collaboration add operations later, never by changing these.

## 1. Principles

- **Commands and queries.** A command changes data and names its `session`. A query reads and never changes anything. The core returns error codes and message keys, never UI text.
- **Pen down means no IPC.** While the pen touches, the UI neither calls the core nor writes to the DOM (plan, "Darstellung"). At pen-up the ink engine encodes the stroke (paigares-ink in WASM), gives it a UUIDv7 and calls `ink.add`. Events that arrive while the pen is down are queued; the UI fetches what they name after pen-up. What the UI learns during a stroke waits for pen-up as well: the first pen contact is kept in memory and `prefs.set {pen_seen: true}` follows after that stroke ends, or at the first pen hover.
- **Ids from the session.** The UI generates the ids of strokes, courses, sections and of a page that comes into being with its first stroke (`IdGenerator` in `id.ts`, UUIDv7, strictly rising per session). The core generates only session ids. The first page of a section has a derived id (§4).
- **Idempotent commands.** A command's ids are its idempotency key (plan: "jeweils mit ihrer UUIDv7 als Idempotenzschlüssel"). Repeating `course.create`, `section.create` or `ink.add` with the same ids and arguments returns the original answer; the same ids with other arguments are `conflict`/`error.id_exists` (`error.stroke_exists` for strokes). A call that changes nothing, such as a retried `ink.add` (with `new_page` naming a page that already exists in that section), adds no journal step and keeps redo. So a retry after `internal` or a double tap never creates two things.
- **Durability.** A command resolves only after its change is committed to SQLite (WAL, `synchronous=FULL`). Concurrent calls may share one group commit; none resolves before the commit. A resolved `ink.add` or `ink.erase` therefore survives `kill -9` (Test 1 gate: 100 kill runs lose at most the stroke whose call had not resolved). When the commit fails, the command rejects with `storage_full` or `internal` (retryable) and changes nothing; the UI keeps the stroke and retries with the same ids.
- **One response, then events.** The response tells the calling session everything it needs. Events tell everyone else (other windows, other screens of the same window). An `ink_changed` event carries the session that caused it; that session ignores it.
- **Names** follow the plan's glossary: course (Kurs), section (Termin; in Test 1 only `lecture`, shown as "Vorlesung 3"), page, stroke. The UI never shows "Termin".

## 2. Transport

### 2.1 Tauri commands of the app shell

| Command | Arguments | Answer | Used for |
| --- | --- | --- | --- |
| `call` | `{ name, args }` (JSON) | JSON | Operations without bytes |
| `call_bin` | raw request body: a call frame (§3.1) | JSON, or raw bytes (an ink batch) for a `query_bin` | Operations with bytes, desktop |
| `subscribe` | `{ topics: Topic[], events: Channel<ApiEvent> }` | subscription id (u32) | Events |
| `unsubscribe` | `{ id }` | null | Ends a subscription; unknown ids are ignored |

- `OPS[name]` in `generated/api.ts` says how an operation travels: `bytesIn` (a `command_bin`: the request carries an ink batch), `bytesOut` (a `query_bin`: the answer is an ink batch). `TauriBackend` picks the command from it.
- **Raw bodies.** Tauri sends a `Uint8Array` argument as the raw body of the IPC request on Linux, Windows and macOS (custom protocol). The shell reads it with `tauri::ipc::Request::body()` (`InvokeBody::Raw`) and answers bytes with `tauri::ipc::Response`, which the UI receives as an `ArrayBuffer`. On Linux this is checked in the real app (WebKitGTK, `e2e/app`): frames go in as raw bodies and ink batches come back as `ArrayBuffer`s. Where the WebView cannot send a body, Tauri falls back to `postMessage` and the frame arrives as a JSON array of numbers; the shell accepts that form too.
- **Surface.** The shell exposes exactly these four commands. `call_bin` carries bytes, which ADR-0017's `call`/`subscribe` pair cannot; `unsubscribe` ends a subscription before its window closes. Android has no raw request bodies (Tauri's `ipc-protocol.js`); its transport is decided by SP-IPC-ANDROID (ADR-0017, Proposed) and is not part of Test 1. Whatever it decides carries the same call frame, so the core keeps one decoder.
- **Errors** reject the `invoke` promise with an `ApiError` (`{code, msg_key, params?, retryable}`); `BackendError.from` wraps it.
- **Events** travel as JSON over the Tauri `Channel`. They never carry stroke bytes, so they stay far below Tauri's 8 KiB direct-eval limit; the UI fetches bytes with `ink.strokes`.
- **Windows.** The shell remembers which window opened which session and subscription, and closes them when the window closes or reloads. Before a window closes, the shell fires the cancelable DOM event `paigares:close` on its page; a page that cancels it keeps the window for now and closes it itself with `plugin:window|destroy` (strokes that are not saved yet: `packages/ui/src/lib/closing.svelte.ts`). A page that does not answer keeps nothing: a second request closes the window, or 5 s. When the process that shows the page ends (a crash of the web engine), the shell loads the page again, at most three times in a minute (Linux and macOS, `crates/app/src/recovery.rs`); that counts as a reload.
- **Data.** One core per app process, on `library.sqlite` in the platform's data directory of the app id; the environment variable `PAIGARES_DATA_DIR` names another directory (tests, support; `docs/runbooks/test-1.md`).

### 2.2 MockBackend

`@paigares/api/mock` runs the same contract in memory for UI work and browser e2e: `new MockBackend()` starts empty, `demoBackend('de' | 'en')` brings seven courses from the plan's Fachprofil table with lectures, a little ink and one lecture in the trash. It differs from the core in three ways: nothing is saved, stroke bytes are checked only for their version byte and bounds, and undo compares fields of rows and remembers which session wrote each one last, where the core keeps keys of Loro maps and their peers (with the same outcome, §5; `crates/core/tests/contract.rs` and `mock.test.ts` run the same scenarios). First page ids are derived with BLAKE3 (`firstPageId` in `id.ts`, `@noble/hashes`, MIT) and pass the vector.

## 3. Byte layouts

All integers are little-endian. An id is its 16 UUID bytes (big-endian, as the UUID). Decoders reject anything not described here; the error is `bad_request` with key `error.frame_invalid` for a call frame and `error.batch_invalid` for an ink batch, each with parameters `reason` (the kind below) and `offset`.

### 3.1 Call frame

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | magic `PGC1` |
| 4 | 2 | u16 name length N, 1 to 64 |
| 6 | N | operation name, ASCII `[a-z._]` |
| 6 + N | 4 | u32 arguments length J |
| 10 + N | J | arguments: JSON (UTF-8), the request without `payload` |
| 10 + N + J | rest | payload: the ink batch of a `command_bin`; empty for a `query_bin` |

Rejected: wrong magic (`magic`), bad name (`name`), short input (`truncated`). A frame above `FRAME_MAX`, or arguments above 1 MiB, is `payload_too_large` with the same key `error.frame_invalid` and reason `too_large`. The app shell checks the size of a frame before it copies it, also when Tauri hands the frame over as a JSON array of numbers (`crates/app/src/lib.rs`).

### 3.2 Ink batch v1

The same layout carries strokes in both directions: the payload of `ink.add` and `ink.erase`, and the answer of `ink.page` and `ink.strokes`.

**Header, 36 bytes**

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | magic `PGIB` |
| 4 | 1 | version `1` |
| 5 | 3 | reserved, 0 |
| 8 | 16 | page id; in a request it must equal the `page` argument |
| 24 | 8 | u64 `rev`: the page's change counter; 0 in requests |
| 32 | 4 | u32 record count; at most 10,000 in a request |

**Record**, repeated `count` times

| Size | Field |
| --- | --- |
| 16 | stroke id (UUIDv7; in requests the core rejects other versions: `error.stroke_invalid`, reason `id`) |
| 1 | flags: b0 transform follows, b1 style follows, b2 author follows; b3 to b7 are 0 |
| 3 | reserved, 0 |
| 4 | u32 stroke length L, at least 1 |
| L | the stroke in stroke format v1 (architecture §4.3, `crates/ink/README.md`), unchanged |
| 24 | if b0: transform, six f32 `a b c d e f` (the page's `ink_xf` entry without its version byte) |
| 8 | if b1: style override (below; the page's `ink_style` entry without its version byte) |
| 16 | if b2: author `UserId` (the page's `ink_author` entry); only in answers: the core rejects a request record with b2 (`error.batch_invalid`, reason `author`, with `index`) |

**Transform.** `x' = a·x + c·y + e`, `y' = b·x + d·y + f` in page units (an A4 page is 1000 units wide), like `DOMMatrix`. Absent means identity. Every entry is finite with |v| ≤ 10⁶ and |ad − bc| ≥ 10⁻⁶; anything else is `transform`.

**Style override, 8 bytes**

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | flags: b0 colour, b1 width, b2 tool (reserved, 0 in v1), b3 hidden (reserved, 0 in v1); others 0 |
| 1 | 1 | colour byte as in stroke v1: ink 0–7, highlighter 16–20, 255 custom; 0 without b0 |
| 2 | 4 | r, g, b, tone (0 light, 1 dark) for colour 255; otherwise 0 |
| 6 | 2 | u16 width in 0.01 page units, at least 1 with b1; 0 without |

**Stored form.** The page's `ink_style` entry is `[version = 1]` followed by these 8 bytes, as `ink_xf` is `[version = 1]` followed by the 24 transform bytes; the batch carries both without the version byte. This replaces the sketch in architecture §4.2 (`v, flags: color?|tool?|hidden`), which had no width; b2 and b3 keep its tool and hidden flags for later.

**Rules.** No stroke id twice in a batch (`duplicate_id`). No bytes after the last record (`trailing`). Other kinds: `version`, `reserved`, `too_many` (more than 10,000 records in a request, answered as `payload_too_large`; an answer of `ink.page` holds every stroke of its page, however many, and both decoders read it), `empty_stroke`, `style`. The batch decoder does not decode the strokes; the core runs `paigares_ink::decode` on each one (`error.stroke_invalid` with `index` and `reason`). The batch format has its own version byte: a new layout is version 2, read next to version 1.

**Sizes.** A stroke is 20–28 B plus 4–6 B per point (architecture §4.3); a record adds 24 B, plus 24 + 8 + 16 for transform, style and author. A request stays under 4 MiB (`Limits.update_batch`), else `payload_too_large`.

## 4. Ids

- Text: 26 characters of Crockford base32, upper case, first digit 0–7; sorts like the bytes. `id.ts` and `crates/model/src/id.rs` pass the same vectors.
- UUIDv7 from the session for strokes and new pages. `IdGenerator.next()` counts the 74 random bits up by one when the clock stands still or steps back (RFC 9562 §6.2, method 2).
- The first page of a section: `first_page_id(section)` = UUIDv8 from BLAKE3 in key-derivation mode, context `paigares v1 first page of section`, over the parts `[section bytes, the counter 1 as u32 LE]`, each part preceded by its length as u64 LE (plan: "erste Seite eines Termins: BLAKE3(Termin ‖ 1)"); the first 16 bytes of the hash with version 8 and variant bits set. Pinned in the vectors; Rust and TypeScript both pass them.
- `SessionId` is a UUIDv7 from the core, never stored.

## 5. Sessions and the undo journal

- `session.open` gives a window its session: its own Loro peer and its own journal. `session.close` drops the journal. Closing an unknown session succeeds, so a reload can close blindly.
- **Journal** (plan, "Rückgängig"): one per session over all pages and courses, 200 steps, only the session's own commands (`OPS[name].undo`). Every command is one step, also when it spans pages (`ink.move_to_page`) or creates several things (`course.create`). A new step clears redo.
- **Undo and redo** return `UndoResult`: `applied` (false with nothing to do), `location` (where the step happened, §6.6), `ink` (the `InkDelta` per page: the session fetches `upserted` with `ink.strokes` and removes `removed`), and the new `undo` state.
- **Never someone else's change** (plan, invariant I10: "Rückgängig trifft nie Fremdes"). A step is a set of keys it wrote: a stroke's presence, transform (`ink_xf`) and style (`ink_style`); a course's title, paper and trash flag; a section's and a page's trash flag. Undo or redo writes a key back only where all of this holds; any other key is skipped, and the rest of the step applies:
  1. the key still holds the value the step wrote;
  2. the session itself wrote the key last. Another window that wrote the same value again still owns the key: A renames a course to "X", B renames it to "Y" and back to "X", and A's undo leaves the title alone;
  3. the place of the key is still there: ink needs its page, a page its course and, to come back, its section, a section its course. They are gone after a purge, or when the window that created them undid that. So ink is never put where nobody can reach it: B's redo of a stroke on a page whose creation A has undone does nothing.

  Example: window A moves stroke S, window B moves S again, A undoes: S keeps B's move. A stroke another window added in between stays; a stroke erased elsewhere stays erased. A step whose every key is skipped is dropped and the next one is tried, so one press always changes something when anything is left. What was actually written becomes the step for the other direction. The core keeps its own journal of keys per session and asks Loro for the last peer of a key (`crates/core/src/engine/undo.rs`; Loro's `UndoManager` cannot span documents); the mock compares fields and remembers their last session. Where the two ever differ, the core is right.
- **Undoing a creation** (`course.create`, `section.create`, and the page of an `ink.add` with `new_page`) removes the created course, section or page only while it holds nothing another session added: no ink on the page, no other pages in the section, no other sections in the course. Otherwise the item stays live with that content, so nothing becomes unreachable (I4, I10). An item removed this way was empty, so nothing goes to the trash; redo brings it back.
- Not in the journal: `prefs.set`, `position.set`, `trash.purge`, `trash.empty`, sessions, queries. Purging drops the steps of every session that touch what was purged.

## 6. Operations

Requests and responses are the Rust types of the same name (`ops.rs`); TypeScript sees them in `generated/types.ts`. "Undo" says whether the command joins the journal. Errors list the specific keys; every operation can also fail with `bad_request`/`error.bad_arguments` (arguments do not fit), `not_found`/`error.session_unknown` (commands), `storage_full` and `internal` (retryable).

### 6.1 Sessions

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `session.open` | command | `{}` → `SessionOpened {session, user, undo_limit}` | no | – (a window holds at most 16 sessions; see below) |
| `session.close` | command | `{session}` → null | no | – |

**Caps per window.** The core counts sessions and subscriptions per window (the owner the shell names, §2.1). A window holds at most 16 sessions and 64 subscriptions. With one more, the oldest is closed and no error is returned: a leak in the UI must not lock a window out. A command that names a closed session fails with `not_found`: `error.session_unknown`. One subscription names at most 4,096 topics (the editor names one per page of a lecture); more is `payload_too_large` with `error.payload_too_large` and the parameter `max`.

### 6.2 Library and courses

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `library.list` | query | `{}` → `Library {courses: CourseSummary[]}`, newest change first; trashed courses left out | – | – |
| `course.create` | command | `{session, id, section, title}` → `CourseCreated {course, section, page, undo}` | yes | `bad_request`: `error.title_empty`, `error.title_too_long` (`max`), `error.title_invalid`; `conflict`: `error.id_exists` |
| `course.get` | query | `{course}` → `Course {…, sections}`, sections not in the trash by kind and number | – | `not_found`: `error.course_not_found`; `conflict`: `error.in_trash` |
| `course.rename` | command | `{session, course, title}` → `Applied` | yes | as create and get |
| `course.set_paper` | command | `{session, course, paper}` → `Applied` | yes | as get |
| `course.trash` | command | `{session, course}` → `Applied` | yes | as get |

`course.create` asks only for the name (trimmed, 1–120 characters, no control characters); `id` and `section` are fresh UUIDv7 from the UI. It creates the course with paper Kariert 5 mm and A4, Vorlesung 1 and that lecture's first page (§4); the UI opens the page. Paper belongs to the course: every page follows `course.set_paper`, no ink moves.

**Endless paper.** With format `endless` the pages of a section are drawn as one continuous strip in page order, without page breaks and without the extra empty page of §6.4. New ink goes to the last page, which grows with its ink (`ink_bottom`). Switching a course to endless keeps its pages; switching back to A4 shows them as pages again.

### 6.3 Sections

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `section.create` | command | `{session, id, course}` → `SectionCreated {section: SectionRef, page, undo}` | yes | as `course.get`; `conflict`: `error.id_exists` |
| `section.trash` | command | `{session, course, section}` → `Applied` | yes | `not_found`: `error.section_not_found`; `conflict`: `error.in_trash` |

`section.create` makes the next lecture with the UI's `id`: number = highest lecture number of the course + 1, counting lectures in the trash. Numbers never repeat, so a restored lecture keeps its number and trash rows never read the same. Trashing Vorlesung 4 by mistake is covered by undo and the 10 s toast.

### 6.4 Pages

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `page.list` | query | `{course, section}` → `Pages {course, section, paper, pages: PageSummary[]}` in order | – | as `section.trash` |
| `page.trash` | command | `{session, page}` → `Applied` | yes | `not_found`: `error.page_not_found`; `conflict`: `error.in_trash` |

`PageSummary` has `number` (position among pages not in the trash, from 1), `rev`, `strokes`, `ink_bottom` (lowest ink point after transforms, page units) and, on a slide page, `background` (`PageBackground {blob, page, rect}`, §6.11), so endless paper and the page overview can be laid out before the ink loads. On A4 paper the UI shows one more, empty page after the last; it comes into being with its first stroke (`ink.add` with `new_page`). Endless paper shows no extra page (§6.2). Restoring goes through `trash.restore`.

### 6.5 Ink

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `ink.page` | query_bin | `{page}` → ink batch of all strokes | – | `error.page_not_found` |
| `ink.strokes` | query_bin | `{page, ids}` → ink batch of those ids still on the page | – | `error.page_not_found`; `payload_too_large`: `error.too_many_ids` |
| `ink.add` | command_bin | `{session, page, new_page?}` + ink batch → `Applied` | yes | `not_found`: `error.page_not_found`, `error.course_not_found`, `error.section_not_found`; `bad_request`: `error.batch_invalid`, `error.stroke_invalid`, `error.bad_arguments` (reason `page`: the id of a new page is not a UUIDv7); `payload_too_large`: `error.batch_invalid` (reason `too_large`, a request above 4 MiB); `conflict`: `error.stroke_exists`, `error.page_elsewhere` |
| `ink.erase` | command_bin | `{session, page, remove, parents}` + ink batch of pieces → `Applied` | yes | as add |
| `ink.transform` | command | `{session, page, ids, matrix}` → `Applied` | yes | `error.page_not_found`, `error.in_trash`, `bad_request`: `error.matrix_invalid` |
| `ink.restyle` | command | `{session, page, ids, colour}` → `Applied` | yes | as transform |
| `ink.move_to_page` | command | `{session, from, to, ids, matrix}` → `Applied` | yes | as transform; `bad_request`: `error.same_page`, `error.other_course`; `conflict`: `error.stroke_exists` |

- **`ink.add`** stores the records as they are; the core sets the author to the session's user (requests carry no author). With `new_page: {course, section}` and a page id that does not exist yet, the page is appended to the section in the same step. Adding an id that is already on the page with the same bytes changes nothing (a retry is harmless, §1); other bytes under that id are `error.stroke_exists`. Records may carry a transform and a style (paste of a copied selection).
- **The pen never loses ink.** `ink.add` and `ink.erase` succeed on a page that is in the trash or whose section or course is, also with `new_page` in a trashed section: another window may have trashed it while this one was writing (plan: "Eine gelöschte Seite mit neuer Tinte bleibt im Papierkorb, mit Wiederherstellen"). The ink is stored, the page stays in the trash, and `Applied.in_trash` is true, so the UI offers "Wiederherstellen". Only a page that is gone is `not_found`: a purged one, or one whose creation was undone (§5). The core no longer knows where such a page belonged, so the editor names `new_page` with every `ink.add`, also for a page in its list: a stroke written while the undo of the page's first stroke is under way makes the page again, under its id, instead of being refused. For a page that exists in that section `new_page` changes nothing. The lasso commands below still answer `conflict`/`error.in_trash`.
- **`ink.erase`** removes `remove` and adds the pieces of a precise erase; one step. The batch holds the pieces with new ids, and `parents` names, for each record in batch order, the stroke it was cut from, which must be in `remove` (else `error.stroke_invalid`, reason `parent`). A piece carries no transform, style or author (reason `piece`): the core copies all three from its parent, so a piece keeps the author of the stroke it came from (the server checks this later). Whole-stroke erase and lasso delete send a batch with count 0 (36 bytes; an empty payload is `error.batch_invalid`, reason `truncated`) and `parents: []`. Ids not on the page are skipped (another window erased them first), and so are the pieces of a skipped parent.
- **`ink.transform`** sets each stroke's transform to `matrix` after its current one (lasso move and scale). **`ink.restyle`** overrides the colour (`PenColour`: `{ink}` or `{highlighter}`; lasso colour); the stroke bytes never change. Missing ids are skipped. The batch format keeps the width bit of the style override for a later command; Test 1 sets no width.
- **`ink.move_to_page`** ("Auf Seite verschieben…") moves strokes to another page of the same course with their ids, styles and authors, `matrix` after their transform, into the target's coordinates. One step over both pages; undo goes to the source page with the rect of the restored strokes, redo to the target page.
- `Applied.pages` lists the new `rev` of every changed page. The session's engine already shows the change; it keeps `rev` to tell later events apart.

### 6.6 Undo and redo

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `edit.undo` | command | `{session}` → `UndoResult` | – | – |
| `edit.redo` | command | `{session}` → `UndoResult` | – | – |

The undo state arrives with every command's answer and in `undo_changed`; a new session starts with an empty journal, so there is no query for it.

`Location` says where to go: `{at: "library"}` when a course appeared or went to the trash, or was renamed; `{at: "course", course}` when a section appeared or went, or the paper changed; `{at: "page", course, section, page, rect?}` for ink (with the bounding box of the changed strokes in page units, to scroll into view) and for pages. A step over two pages goes to the page where strokes appeared: undo of a move to the source page, redo to the target page.

**A page that is gone.** Undoing the stroke that made a page (`ink.add` with `new_page`) removes the page again (§5). The answer then names the last page of that section that is not in the trash, without `rect`, while `ink` still lists the removed strokes under the page that is gone; when the section has no such page, the answer is `{at: "course", course}`. The UI shows the empty page after the last one, which stands for the page that went (§6.4), and does not jump to the top of the page the answer names. It tells the case by this: `ink` is not empty and none of its entries is on `location.page`.

### 6.7 Preferences

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `prefs.get` | query | `{}` → `Prefs` | – | – |
| `prefs.set` | command | `PrefsSet` (only the fields to change) → `Prefs` | no | `bad_request`: `error.theme_unknown` (`theme`) |

`Prefs`: `appearance` (auto, light, dark; the UI says "System"), `theme_light` and `theme_dark` (variant ids from `packages/design/generated/themes.json`, default `paigares-light` and `paigares-dark`), `language` (system, de, en), `pen` (the Stift: `{kind: fountain | ballpoint | pencil, ink, width}`; default Füller in Tinte, 240) and `highlighter` (the Textmarker: `{colour, width}`; default yellow, 2400), which replaced Test 1's four saved pens on 19 December 2026: a private document without them takes the Stift from the first saved pen that is not a Marker and the Textmarker from the first Marker, and keeps the old `presets` for older builds. `prefs.set` writes only the person's keys whose value changed, so a setting saved on one device never takes back a change another device made to a different one, `eraser {mode: stroke | precise, size: small | medium | large}`, `gestures {two_finger_undo, barrel_erase}` (two-finger tap undoes, three-finger tap redoes; the pen's eraser end and barrel button erase), `handedness` (right, left), `finger_mode` (auto, on), `pen_helper` (auto, off) and `pen_seen` (set after the first pen stroke ends or at the first hover, §1). Language, finger mode, pen helper and pen seen belong to the device (`device_kv`); the rest to the person (private document `prefs`, synced later). The names are the keys of architecture §4.2; `scribble_erase` and `hold_snap` join `gestures` with their features as new fields with defaults.

### 6.8 Reading position

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `position.set` | command | `{session, course, page, y}` → null | no | `not_found`: `error.page_not_found` (also when the page is not in `course`) |
| `position.last` | query | `{}` → `LastPosition {position?: Position {course, section, page, y, at}}` | – | – |

The editor sends `position.set` when a lecture is ready to write on (it records where the person reads, so the app reopens the lecture even when nothing was scrolled), when the page at the top of the view changes and, debounced, when a scroll ends; never while the pen is down. Opening a lecture and laying the pages out again do not show the page indicator; it answers only to a view that moved. `y` is the top of the view on that page in page units. The core keeps it per course in the private document's `positions`. `position.last` answers the most recent one, or nothing when its page is gone or in the trash; at start the UI opens it when `at` is less than 2 h ago (plan, "Start"), else the library.

### 6.9 Trash

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `trash.list` | query | `{}` → `Trash {items: TrashItem[]}`, newest first | – | – |
| `trash.restore` | command | `{session, target: TrashRef}` → `Restored {location, undo}` | yes | `conflict`: `error.not_in_trash` |
| `trash.purge` | command | `{session, targets}` → `Purged {items}` | no, irreversible | `conflict`: `error.not_in_trash` |
| `trash.empty` | command | `{session}` → `Purged {items}` | no, irreversible | – |

`TrashRef` is `{kind: "course", course}`, `{kind: "section", course, section}` or `{kind: "page", page}`. A `TrashItem` names what the UI shows ("Seite 4, Vorlesung 3, Theoretische Informatik"): `course_title`, `section`, `page_number`, `trashed_at` and `purge_at` (30 days later; the core purges due items when it starts and when the trash is listed). Restoring brings back any trashed course or section above the item, so it is reachable again. Purging a course or section deletes everything in it. Trashing is not destructive (`.ux-profile.md`): no dialog, a 10 s undo toast. Only purge and empty need a named confirmation.

### 6.10 Import from 0.3 (Test 2)

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `import.legacy` | command | `{session, root}` → `ImportReport {ok, counts, deviations}` | no | `not_found`: `error.import_folder`; `forbidden` from a window, which never names a path (ADR-0017); `not_implemented` in the browser build and the mock |

The name has no digits because call frames allow none (§3.1). `root` is a Paigares 0.3 folder (`~/Paigares` or a 0.3 hub's data folder); it is only read. Each notebook becomes a course with one lecture holding its pages in 0.3's order; removed pages and notebooks of the 0.3 trash go to the trash; a page's PDF becomes a blob and its `meta.bg`. Ids derive from the 0.3 data (ADR-0029), so a second device writes the same documents. A notebook is imported once: the library's `imported` map notes its course in the same change that writes it, and a later run skips it (whatever the person removed since stays removed), imports only new notebooks, and reports the skipped ones as `notebook_skipped`. The core saves notebook by notebook and then reads the notebooks of this run back and compares them with the 0.3 data. `root` may itself be a link; below it the import follows no links and reads only regular files, at most 64 MiB per JSON file, 256 MiB per PDF and 4 GiB in all (skipped notebooks are not read beyond `notebook.json` and do not count). A linked notebook folder or a link inside one, or a linked trash folder (`notebook_linked`), and a notebook that reaches a limit (`file_too_large`) are left out whole, not marked, and reported as errors, so a later run can take it. The import writes only values a load accepts (a background with an invalid rectangle is left out and reported). A `Deviation` is `{notebook, page?, stroke?, kind, severity}`: positions from 0, never content; `severity` is `info` (the documented mapping changed something), `source` (0.3's data is broken there) or `error` (the result differs; `ok` is false). `crates/model/src/import.rs` lists the kinds; `paigares import-v03 <dir> --data <dir> --report <file>` runs it from the command line.

### 6.11 PDF slides (Test 2)

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `pdf.choose` | command | `{}` → `PdfChosen {chosen: "file", token, name}` or `{chosen: "cancelled"}` | – | `not_implemented`: `error.not_implemented` (no dialog); `conflict`: `error.dialog_open` |
| `pdf.file` | query | `{token}` → `PdfFileInfo {name, size}` | – | `not_found`: `error.file_token`, `error.pdf_unreadable`; `bad_request`: `error.pdf_invalid`; `payload_too_large`: `error.pdf_too_large` (`max`, `size`) |
| `pdf.read` | query_bin | `{token, offset, len}` → the file's bytes | – | as `pdf.file` |
| `pdf.import` | command | `{session, course, section, new_lecture?, token, pages: [{w, h}]}` → `PdfImported {blob, pdf_pages, pages, created, already, undo}` | yes | as `pdf.file`, and as `section.trash`; `bad_request`: `error.pdf_page_size`, `error.pdf_empty`; `payload_too_large`: `error.pdf_pages` (`max`); `conflict`: `error.in_trash`, `error.id_exists`, `error.pdf_import_running`, `error.file_busy` |
| `pdf.store` | command | `{token}` → `PdfStored {blob}` | – | as `pdf.file`; `storage_full`: `error.storage_full`; `conflict`: `error.pdf_import_running`, `error.file_busy` |
| `pdf.remove` | command | `{session, course, section, blob, lecture?}` → `PdfRemoved {trashed, kept, lecture_trashed, undo}` | yes | as `section.trash` |
| `blob.read` | query_bin | `{blob, offset, len}` → the blob's bytes | – | `not_found`: `error.blob_not_found` (not on this device, nothing known of it), `error.blob_on_its_way` (being fetched from the home server), `error.blob_not_on_server` (the home server does not have it either, or its copy is spoiled; ADR-0051) |

The page never names a file (ADR-0017, ADR-0041). A file dropped on a window reaches the core from the app's native side, which opens it once and grants it to that window. Only that window gets `file_dropped {token, name, window}` (topic `files`), and only its calls can use the token in `pdf.file`, `pdf.read` and `pdf.import`. They all use the file opened at the drop, never its path. A token is used up by a successful `pdf.import`. The core keeps at most 16 grants and drops the oldest, and drops a window's grants when it closes or reloads. An unknown or used token, or one of another window, gives `error.file_token` and nothing else. The file must be a regular file, not a link, of at most 256 MiB with the `%PDF-` header in its first KiB. One import runs at a time: another one meanwhile gets `error.pdf_import_running`, and one of a file whose import runs gets `error.file_busy`, both at once. `pdf.store` copies the granted file into the blob store ahead of the import, off the core's queue and without the engine, so strokes are saved while a large file is copied; it counts as an import under way, keeps the grant and changes nothing in the library. The `pdf.import` that follows does not copy again and only writes the pages, in one step; the window sends it in its turn behind the strokes written so far, and the core reads in that step which page is the lecture's blank first page. `already` says that the lecture showed the PDF before and nothing changed (`created` is also 0 for a PDF of one page that went onto the blank first page). `pdf.remove` takes the slides of a PDF out of a lecture where `edit.undo` cannot, in one undo step: a page the import made that holds no ink goes to the trash; a page that was there before, or any page with ink, stays and only loses its background; with `lecture` a lecture that holds nothing but empty pages and empty slides goes to the trash as a whole. A file over 256 MiB gives `error.pdf_too_large` with `max` and the file's `size`.

"Datei wählen" is `pdf.choose {}` (ADR-0049): the app's native side opens the system file dialog for a PDF over the calling window, the core opens the chosen file as for a drop and grants it to that window, and the answer is `{chosen: "file", token, name}` or `{chosen: "cancelled"}`; no `file_dropped` follows. It waits for the person and runs beside the queue; a second one while a dialog is open gets `error.dialog_open` (`conflict`), and a core without a dialog (a browser, a test) answers `error.not_implemented`. While files are dragged over a window, that window alone gets `file_hover {window, over, dropped}` (topic `files`): `over` while they are over it, and at the end of the drag `dropped`, the number of files of the drop (0 when they left). A drop of more than one file grants none.

The core never parses a PDF (ADR-0041). The UI loads the dropped file with pdf.js through `pdf.read`, detects encrypted and broken files there (pdf.js `PasswordException` and `InvalidPDFException`), and passes the size of each page as shown (crop box and rotation, PDF points) in `pages`. The core takes 1 to 2,000 pages, each side from 1 to 14,400 pt and the height-to-width ratio from 1/8 to 8; otherwise `error.pdf_empty`, `error.pdf_pages` or `error.pdf_page_size`, checked before anything is stored. Then it copies the file into the blob store under its BLAKE3 hash, without holding the core (other calls answer meanwhile), and appends one page per PDF page to the lecture in one step, each with `meta.bg {blob, page, rect}`: the full width of 1000 units, the height in the page's aspect ratio (125 to 8,000 units). A lecture whose only page is empty takes the first slide on that page. With `new_lecture: true`, `section` is a fresh id and the core creates it as the course's next lecture in the same undo step, its first page taking the first slide; a retry finds the lecture and adds nothing. A drop in the editor appends to its lecture, a drop in Kurs makes a new lecture, a drop in the library first asks for the course (owner's decision of 19 December 2026). A portrait page sits like any other: full width, as tall as its ratio needs (A4 portrait about 1415 units). Per-page progress and cancelling are not needed: the core copies and writes once. New slide pages have the ids `BLAKE3(section ‖ blob ‖ page)` as UUIDv8 (`pdf_page_id`). Importing a PDF into a lecture that already shows it (any page, in the trash or not) writes nothing and answers with those pages and `created: 0`. After the answer the UI reloads `page.list`; the course keeps a copy of each background, so `page.list` loads no page documents.

`blob.read` and `pdf.read` answer at most `len` and at most 4 MiB from `offset`, fewer at the end and none past it; pdf.js loads the PDF in ranges through it (`PDFDataRangeTransport`). The `pg://` scheme of ADR-0017 is not built yet.

Text of PDF pages comes from pdf.js in the UI (architecture §5.3); the UI hands it over with `search.set_pdf_text` (§6.12).

### 6.12 Search (Test 2)

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `search.find` | query | `{text, course?, cursor?}` → `SearchResults {hits, total, next?, pending}` | – | `not_found`: `error.course_not_found`; `conflict`: `error.in_trash` (the course); `not_implemented` on storage without search (memory, the browser build) |
| `search.set_pdf_text` | command | `{session, pdf, pages: [[PdfLine {text, rect}]]}` → `null` | no | `payload_too_large`: `error.payload_too_large` (`max`: more than 5,000 pages or 8 MiB of text) |
| `search.rebuild` | command | `{session}` → `SearchRebuilt {documents}` | no | – |

Search finds course titles, lectures and other sections by kind and number ("Vorlesung 3", "VL 3", "Lecture 3", "Blatt 5"), and the text of PDF pages line by line (plan, "PDF und Suche in Test 2"); readings come with Test 3. It follows 0.3's rules (`crates/store/src/search/text.rs`): a word is found as typed, without umlaut dots or with them spelled out (`Übergänge`, `ubergange`, `uebergaenge`), `ß` as `ss`, by its start, inside a longer word from four letters on (`automat` in `Kellerautomat`), and with one typo (two from eight letters on). Every query word must match in the same title or PDF line; only the first 200 characters and twelve words count, and a query without a word of two letters or digits (`QUERY_MIN`) finds nothing. Hits come best first (0.3's scores: the query word for word, then as begun, then all words whole, all words begun, then inside words and typos; a title 5 more), then by course as the library lists it, lecture and page. One hit per course title, section or page; a page's hit is its best line. Courses, lectures and pages in the trash are left out. A page of the answer holds at most 50 hits; `next` is the `cursor` of the following page. A `SearchHit` is `{kind: "course" | "section" | "pdf", course, course_title, section?, page?, page_number?, snippet, matches, rect?}`: `snippet` is about 120 characters around the first match with "…" where cut, `matches` the matching words as `{start, end}` in UTF-16 code units, `rect` the PDF line's rectangle. `search.set_pdf_text` takes the lines of each page of a PDF (page 1 first) from whoever extracted them; every page whose background shows that PDF page is found by it, also pages added later, and new text for the same PDF replaces the old. The text goes with the last page that shows the PDF; text no page shows yet stays while the PDF's blob is stored. A change whose contribution the core knows is indexed in the same transaction; everything else (a Test 1 database, new PDF text, new rules) waits and is indexed in slices of about 8 ms after 300 ms without a call, never at open and never before a stroke's save. `pending` counts the documents that still wait; `search.rebuild` queues every document again. The mock finds course titles only, without typos.

### 6.13 Home server (Test 2)

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `server.status` | query | `{}` → `ServerStatus {state, name?, address?, device?, last_synced?}` | – | – |
| `server.check` | query | `{address, fingerprint?}` → `ServerIdentity {name, address, host, code?, fingerprint?, courses}` | – | `bad_request`: `error.pair_address`, `error.pair_https`, `error.pair_link`, `error.pair_certificate`; `forbidden`: `error.pair_fingerprint`; `unavailable`: `error.pair_unreachable`; `upgrade_required`: `error.pair_version_app`, `error.pair_version_server` |
| `server.connect` | command | `{address, code, fingerprint?}` → `ServerStatus` | no | as `server.check`; `bad_request`: `error.pair_code_malformed`; `unauthorized`: `error.pair_code_invalid` (`tries_left` when fewer than 5 are left), `error.pair_code_expired`, `error.pair_code_used`; `rate_limited`: `error.pair_rate_limited` (`retry_after_s`); `unavailable`: `error.pair_failed` |
| `server.retry` | command | `{}` → `ServerStatus` | no | – |
| `server.pair_code` | command | `{}` → `PairCodeShown {code, expires, address, link}` | no | `conflict`: `error.server_none`; `unauthorized`: `error.server_revoked`; `unavailable`: `error.pair_show_offline` |
| `server.devices` | query | `{}` → `PairedDevices {devices: [{id, name, platform, paired, this}]}` | – | `conflict`: `error.server_none`; `unauthorized`: `error.server_revoked`; `unavailable`: `error.devices_offline` |
| `server.revoke_device` | command | `{device}` → `PairedDevices` | no | as `server.devices`; `not_found`: `error.device_unknown` |

`state` is `none` (not paired), `connecting`, `connected`, `offline` (paired, no connection; the core tries again by itself with a growing wait), `revoked` (the home server removed this device; its notes stay, pairing again connects it) or `outdated` (the home server needs a newer app). The core talks to the home server itself (`paigares_sync::transport`, ADR-0046); the page never opens a connection and never sees the device token, which the core keeps in `device-token` in the data directory, for its owner alone.

`address` is what the person typed: `http://127.0.0.1:8795`, `https://name`, or without a scheme (plain for a loopback address, TLS for any other). Plain HTTP is only for loopback, checked on the resolved address, never on the name; the core resolves a name once and connects to exactly that address (plan, "Loopback ohne TLS"). TLS needs the certificate's `fingerprint` (64 hex digits) and accepts that certificate only; plain HTTP beside a fingerprint is refused (`error.pair_link`), because nothing could be checked against it. `server.check` also takes a whole pairing link, `paigares://pair?s=<address>&c=<code>&fp=<fingerprint>`, and answers its parts, so the form can fill itself; a link never connects by itself. `server.check` changes nothing. `server.connect` changes nothing unless the home server accepted the code: then the device adopts the account (its courses join the account's library, plan "Koppeln übernimmt das Konto"), keeps the token and starts to sync. A code that cannot be one (not 8 or 16 characters of the code alphabet) is refused without a request. `server.revoke_device` on this device itself ends its pairing: the status is `none` again. The home server also removes every device that was paired with a code the removed device showed, so the answer can lack more than one device, and removing the device this one was paired through removes this one too.

These calls wait for the network (at most about 25 s for one that gets no answer) and run off the core's queue, each on a thread of its own, so writing is never held up by them.

## 7. Events

`Backend.events(topics, onEvent)`; `Topic` is `{topic: "library" | "prefs" | "trash" | "status" | "files" | "server"}`, `{topic: "course", course}`, `{topic: "page", page}` or `{topic: "session", session}`.

| Event (`type`) | Topic | Meaning |
| --- | --- | --- |
| `library_changed` | library | Reload `library.list` |
| `course_changed {course, session?}` | course | Reload `course.get` or `page.list`. `session` is the session whose command caused it; it is absent when no session did (the purge after 30 days in the trash) |
| `ink_changed {session?, delta: InkDelta}` | page | Ink changed; skip if `session` is your own, else fetch `delta.upserted` with `ink.strokes` and drop `delta.removed` |
| `undo_changed {session, undo}` | session | Enable or disable Rückgängig and Wiederholen |
| `prefs_changed {prefs}` | prefs | Apply the preferences |
| `trash_changed` | trash | Reload `trash.list` |
| `save_failed {error}` | status | Background saving failed (compaction, `storage_full`); the core retries; the UI shows it quietly |
| `saved` | status | Saving works again |
| `file_dropped {token, name, window}` | files | A file was dropped on the window `window`; import it with `token` (§6.11) |
| `file_hover {window, over, dropped}` | files | Files are dragged over the window `window`, or the drag ended there with `dropped` files (§6.11) |
| `server_changed {status}` | server | The device's standing with its home server changed (§6.13): paired, connected, offline, removed. Not sent while documents are merely exchanged, so an idle or a syncing app hears nothing |

**The editor and its own changes.** Every ink command changes its course (stroke counts, the time of the last change), so the core sends `course_changed` after each stroke. The editor skips the ones that name its own session: the answer to its command already told it what changed, and a `page.list` per stroke would lay out the page stack again while the person writes. It calls `page.list` itself after the commands whose answer does not list the pages: an `ink.add` that made a page (`new_page`), `page.trash`, `trash.restore`, undo and redo. On endless paper it grows the page from the ink it shows, without a call. A `course_changed` of another session, or of none, reloads the page list as before. Other screens (Bibliothek, Kurs) reload on every `course_changed`, their own included.

Events are hints to reload; a missed event is repaired by the next query. A screen subscribes first and loads after the subscription resolved, so no change falls between the two; it applies only events whose `rev` is newer than the `rev` of what it loaded, and drops an `ink.page` answer that is older than an event it already applied. While the pen is down, events wait in a queue (§1). `save_failed` and `saved` concern background work only (compaction, the retry after `storage_full`): a command that could not be saved rejects instead (§1, "Durability").

## 8. Error keys

`error.<code>` for every `ErrorCode`, plus: `error.unknown_command` (`command`), `error.bad_arguments` (`command`, `reason`), `error.session_unknown`, `error.course_not_found`, `error.section_not_found`, `error.page_not_found`, `error.in_trash`, `error.not_in_trash`, `error.id_exists`, `error.title_empty`, `error.title_too_long` (`max`), `error.title_invalid`, `error.frame_invalid` (`reason`, `offset`; reason `too_large` comes with the code `payload_too_large`), `error.batch_invalid` (`reason`, `offset` or `index`; reason `too_large` for a request above 4 MiB, code `payload_too_large`), `error.stroke_invalid` (`index`, `reason`: `id`, `stroke`, `size` (a stroke above the size a page may hold), `parent`, `piece`), `error.stroke_exists`, `error.page_elsewhere`, `error.too_many_ids`, `error.payload_too_large` (`max`: more than 4,096 topics in one subscription), `error.matrix_invalid`, `error.same_page`, `error.other_course`, `error.theme_unknown` (`theme`), `error.file_token`, `error.file_busy`, `error.pdf_import_running`, `error.pdf_empty`, `error.pdf_unreadable`, `error.pdf_invalid`, `error.pdf_page_size`, `error.pdf_too_large` (`max`), `error.pdf_pages` (`max`), `error.blob_not_found`, `error.blob_on_its_way`, `error.blob_not_on_server`, and the home server's keys of §6.13 (`error.pair_*`, `error.server_none`, `error.server_revoked`, `error.devices_offline`, `error.device_unknown`). The UI translates them in `packages/i18n` (de, en).

## 9. Pen input

`packages/ink/src/input/source.ts` defines how the ink engine receives samples: `InputSource.attach(target, sink)` delivers `SampleBatch`es to `InputSink.batch`. A batch belongs to one pointer with one `kind` (pen, eraser, touch, mouse), one `phase` and one `buttons` value. Phases: `hover`, `down`, `move`, `up` (the stroke is kept), `cancel` (the contact ended without a lift: `pointercancel`, a broken GTK grab, a lost pointer capture, the same pointer going down again, or another pen or mouse going down; a pen's or a mouse's stroke ends at its last sample and is kept, a finger's is dropped; `docs/ink/engine.md` has the rules) and `leave` (a hovering pen left range; never ends a contact). It holds `SAMPLE_STRIDE` = 8 float64 values per sample: `x, y` (CSS px relative to the viewport), `pressure` (0 to 1, NaN when absent), `tiltX`, `tiltY` (degrees, NaN when absent), `time` (ms on the `performance.now()` clock; never float32, which resolves only 1 ms after 2.3 h of uptime), and the contact's `width` and `height` (CSS px, NaN when the source reports no size). The batch flags `pressure`, `tilt` and `contactSize` say which values are real. Palm rejection uses the size (plan: "Kontakte über 35 px gelten nie") and falls back to proximity only when `contactSize` is false. Sources: `pointer` (DOM Pointer Events with coalesced and predicted events) and `gtk` (the Linux pen helper, batches at least every 8 ms over a Tauri Channel, wrapping the pointer source for touch and mouse; setting "Linux-Stifthelfer": Automatisch or Aus).

## 10. Code generation

`cargo xtask codegen` runs the `codegen` example of `paigares-model` with the `ts` feature (a separate build, so ts-rs never enters the normal workspace build), formats the output with the workspace's Prettier and writes `packages/api/src/generated/` (`types.ts`, `api.ts`, `index.ts`). `cargo xtask codegen --check` writes nothing and fails while a file differs, is missing, or is extra. It needs `pnpm install` first. Every type keeps its Rust doc comment; `Event` is called `ApiEvent` in TypeScript so it never shadows the DOM's `Event`.

## 11. Review notes

The contract review of 13.12.2026 was applied in full except for these points, where the contract deviates from the proposed fix, and the parts that belong elsewhere.

- **Undoing a creation removes an empty item instead of trashing it.** The review proposed moving it to the trash. Undo removes it only when it holds nothing another session added (§5), so the trash would gain an empty "Seite 2" every time someone undoes the first stroke on a new page, with nothing worth restoring. Content written by another window keeps the item live, which is the part of the fix that protects data. The core may keep a tombstone internally for later sync.
- **`ink.erase` also succeeds on a trashed page**, not only `ink.add`: both run at pen-up, and refusing an erase there would bring back strokes the person just erased. Lasso commands keep `error.in_trash`.
- **`course.create` takes the id of Vorlesung 1 as well** (`section`), so a retry returns the same section and page without the core keeping a table of past answers.
- **`position.last` answers `LastPosition {position?}`** instead of a bare optional, so the answer stays a JSON object like every other answer.
- **Gestures:** `pinch_zoom` was dropped rather than added to architecture §4.2: zoom has its buttons and pinch is plain navigation. `finger_taps` and `pen_buttons` became `two_finger_undo` and `barrel_erase`.
- **`InkRestyle.width` and `edit.undo_state` were dropped** (finding on speculative surface). The width bit of the style override stays in batch v1, which freezes with Test 1.
- **Outside this contract's paths** (requested from their owners): the lines for the plan's "Entscheidungen beim Bau" (IPC surface `call`, `call_bin`, `subscribe`, `unsubscribe`; stored `ink_style` v1 with width; first-page derivation; preference names), the capability list in `crates/app`, the core's I10 property test and the kill-harness assertion that every resolved `ink.add` survives, and unit tests for `packages/ink/src/input/source.ts` (the package has no test runner yet).
