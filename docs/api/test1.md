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
- **Pen down means no IPC.** While the pen touches, the UI neither calls the core nor writes to the DOM (plan, "Darstellung"). At pen-up the ink engine encodes the stroke (paigares-ink in WASM), gives it a UUIDv7 and calls `ink.add`.
- **Ids from the session.** The UI generates stroke ids and the id of a page that comes into being with its first stroke (`IdGenerator` in `id.ts`, UUIDv7, strictly rising per session). The core generates course, section and session ids. The first page of a section has a derived id (§4).
- **One response, then events.** The response tells the calling session everything it needs. Events tell everyone else (other windows, other screens of the same window). An `ink_changed` event carries the session that caused it; that session ignores it.
- **Names** follow the plan's glossary: course (Kurs), section (Termin; in Test 1 only `lecture`, shown as "Vorlesung 3"), page, stroke. The UI never shows "Termin".

## 2. Transport

### 2.1 Tauri commands of the app shell

| Command | Arguments | Answer | Used for |
| --- | --- | --- | --- |
| `call` | `{ name, args }` (JSON) | JSON | Operations without bytes |
| `call_bin` | raw request body: a call frame (§3.1) | JSON, or raw bytes (an ink batch) for a `query_bin` | Operations with bytes, desktop |
| `call_b64` | `{ frame }`: the call frame in base64 | `{ json }` or `{ b64 }` | Operations with bytes where IPC has no raw request body |
| `subscribe` | `{ topics: Topic[], events: Channel<ApiEvent> }` | subscription id (u32) | Events |
| `unsubscribe` | `{ id }` | null | Ends a subscription; unknown ids are ignored |

- `OPS[name]` in `generated/api.ts` says how an operation travels: `bytesIn` (a `command_bin`: the request carries an ink batch), `bytesOut` (a `query_bin`: the answer is an ink batch). `TauriBackend` picks the command from it.
- **Raw bodies.** Tauri sends a `Uint8Array` argument as the raw body of the IPC request on Linux, Windows and macOS (custom protocol). The shell reads it with `tauri::ipc::Request::body()` (`InvokeBody::Raw`) and answers bytes with `tauri::ipc::Response`, which the UI receives as an `ArrayBuffer`.
- **Base64 fallback.** On Android, Tauri's `ipc-protocol.js` never uses the custom protocol, so a request carries JSON only (architecture §1, step 3). `TauriBackend({ rawBodies: false })` then sends the same frame base64-encoded through `call_b64`. The frame layout is the same, so the core has one decoder. Test 1 runs on Linux and uses raw bodies; the fallback exists so that the contract does not change for Android.
- **Errors** reject the `invoke` promise with an `ApiError` (`{code, msg_key, params?, retryable}`); `BackendError.from` wraps it.
- **Events** travel as JSON over the Tauri `Channel`. They never carry stroke bytes, so they stay far below Tauri's 8 KiB direct-eval limit; the UI fetches bytes with `ink.strokes`.
- **Windows.** The shell remembers which window opened which session and subscription, and closes them when the window closes or reloads.

### 2.2 MockBackend

`@paigares/api/mock` runs the same contract in memory for UI work and browser e2e: `new MockBackend()` starts empty, `demoBackend('de' | 'en')` brings seven courses from the plan's Fachprofil table with lectures, a little ink and one lecture in the trash. It differs from the core in four ways: nothing is saved, the first page of a section gets a mock id (no BLAKE3), stroke bytes are checked only for their version byte and bounds, and undo restores whole rows.

## 3. Byte layouts

All integers are little-endian. An id is its 16 UUID bytes (big-endian, as the UUID). Decoders reject anything not described here; the error is `bad_request` with key `error.batch_invalid` and parameters `reason` (the kind below) and `offset`.

### 3.1 Call frame

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | magic `PGC1` |
| 4 | 2 | u16 name length N, 1 to 64 |
| 6 | N | operation name, ASCII `[a-z._]` |
| 6 + N | 4 | u32 arguments length J |
| 10 + N | J | arguments: JSON (UTF-8), the request without `payload` |
| 10 + N + J | rest | payload: the ink batch of a `command_bin`; empty for a `query_bin` |

Rejected: wrong magic (`magic`), bad name (`name`), short input (`truncated`).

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
| 32 | 4 | u32 record count, at most 10,000 |

**Record**, repeated `count` times

| Size | Field |
| --- | --- |
| 16 | stroke id (UUIDv7) |
| 1 | flags: b0 transform follows, b1 style follows, b2 author follows; b3 to b7 are 0 |
| 3 | reserved, 0 |
| 4 | u32 stroke length L, at least 1 |
| L | the stroke in stroke format v1 (architecture §4.3, `crates/ink/README.md`), unchanged |
| 24 | if b0: transform, six f32 `a b c d e f` (the page's `ink_xf` entry without its version byte) |
| 8 | if b1: style override (below; the page's `ink_style` entry) |
| 16 | if b2: author `UserId` (the page's `ink_author` entry); only in answers |

**Transform.** `x' = a·x + c·y + e`, `y' = b·x + d·y + f` in page units (an A4 page is 1000 units wide), like `DOMMatrix`. Absent means identity. Every entry is finite with |v| ≤ 10⁶ and |ad − bc| ≥ 10⁻⁶; anything else is `transform`.

**Style override, 8 bytes**

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | flags: b0 colour, b1 width; others 0 |
| 1 | 1 | colour byte as in stroke v1: ink 0–7, highlighter 16–20, 255 custom; 0 without b0 |
| 2 | 4 | r, g, b, tone (0 light, 1 dark) for colour 255; otherwise 0 |
| 6 | 2 | u16 width in 0.01 page units, at least 1 with b1; 0 without |

**Rules.** No stroke id twice in a batch (`duplicate_id`). No bytes after the last record (`trailing`). Other kinds: `version`, `reserved`, `too_many` (answered as `payload_too_large`), `empty_stroke`, `style`. The batch decoder does not decode the strokes; the core runs `paigares_ink::decode` on each one (`error.stroke_invalid` with `index` and `reason`). The batch format has its own version byte: a new layout is version 2, read next to version 1.

**Sizes.** A stroke is 20–28 B plus 4–6 B per point (architecture §4.3); a record adds 24 B, plus 24 + 8 + 16 for transform, style and author. A request stays under 4 MiB (`Limits.update_batch`), else `payload_too_large`.

## 4. Ids

- Text: 26 characters of Crockford base32, upper case, first digit 0–7; sorts like the bytes. `id.ts` and `crates/model/src/id.rs` pass the same vectors.
- UUIDv7 from the session for strokes and new pages. `IdGenerator.next()` counts the 74 random bits up by one when the clock stands still or steps back (RFC 9562 §6.2, method 2).
- The first page of a section: `first_page_id(section)` = UUIDv8 from BLAKE3 in key-derivation mode, context `paigares v1 first page of section`, over the length-prefixed parts `[section bytes, 1 as u32 LE]` (plan: "erste Seite eines Termins: BLAKE3(Termin ‖ 1)"). Pinned in the vectors.
- `SessionId` is a UUIDv7 from the core, never stored.

## 5. Sessions and the undo journal

- `session.open` gives a window its session: its own Loro peer and its own journal. `session.close` drops the journal. Closing an unknown session succeeds, so a reload can close blindly.
- **Journal** (plan, "Rückgängig"): one per session over all pages and courses, 200 steps, only the session's own commands (`OPS[name].undo`). Every command is one step, also when it spans pages (`ink.move_to_page`) or creates several things (`course.create`). A new step clears redo.
- **Undo and redo** return `UndoResult`: `applied` (false with nothing to do), `location` (where the step happened, §6.6), `ink` (the `InkDelta` per page: the session fetches `upserted` with `ink.strokes` and removes `removed`), and the new `undo` state. They restore only what the step changed: a stroke another window added in between stays. If a step's strokes are gone (erased elsewhere), undo applies the rest.
- Not in the journal: `prefs.set`, `trash.purge`, `trash.empty`, sessions, queries. Purging drops the steps of every session that touch what was purged.

## 6. Operations

Requests and responses are the Rust types of the same name (`ops.rs`); TypeScript sees them in `generated/types.ts`. "Undo" says whether the command joins the journal. Errors list the specific keys; every operation can also fail with `bad_request`/`error.bad_arguments` (arguments do not fit), `not_found`/`error.session_unknown` (commands), `storage_full` and `internal` (retryable).

### 6.1 Sessions

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `session.open` | command | `{}` → `SessionOpened {session, user, undo_limit}` | no | – |
| `session.close` | command | `{session}` → null | no | – |

### 6.2 Library and courses

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `library.list` | query | `{}` → `Library {courses: CourseSummary[]}`, newest change first; trashed courses left out | – | – |
| `course.create` | command | `{session, title}` → `CourseCreated {course, section, page, undo}` | yes | `bad_request`: `error.title_empty`, `error.title_too_long` (`max`), `error.title_invalid` |
| `course.get` | query | `{course}` → `Course {…, sections}`, sections not in the trash by kind and number | – | `not_found`: `error.course_not_found`; `conflict`: `error.in_trash` |
| `course.rename` | command | `{session, course, title}` → `Applied` | yes | as create and get |
| `course.set_paper` | command | `{session, course, paper}` → `Applied` | yes | as get |
| `course.trash` | command | `{session, course}` → `Applied` | yes | as get |

`course.create` asks only for the name (trimmed, 1–120 characters, no control characters). It creates the course with paper Kariert 5 mm and A4, Vorlesung 1 and that lecture's first page (§4); the UI opens the page. Paper belongs to the course: every page follows `course.set_paper`, no ink moves.

### 6.3 Sections

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `section.create` | command | `{session, course}` → `SectionCreated {section: SectionRef, page, undo}` | yes | as `course.get` |
| `section.trash` | command | `{session, course, section}` → `Applied` | yes | `not_found`: `error.section_not_found`; `conflict`: `error.in_trash` |

`section.create` makes the next lecture: number = highest lecture number not in the trash + 1 (trash Vorlesung 4 by mistake, and the next one is 4 again). A restored section keeps its number, even if another one has it now.

### 6.4 Pages

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `page.list` | query | `{course, section}` → `Pages {course, section, paper, pages: PageSummary[]}` in order | – | as `section.trash` |
| `page.trash` | command | `{session, page}` → `Applied` | yes | `not_found`: `error.page_not_found`; `conflict`: `error.in_trash` |

`PageSummary` has `number` (position among pages not in the trash, from 1), `rev`, `strokes` and `ink_bottom` (lowest ink point after transforms, page units), so endless paper and the page overview can be laid out before the ink loads. The UI shows one more, empty page after the last; it comes into being with its first stroke (`ink.add` with `new_page`). Restoring goes through `trash.restore`.

### 6.5 Ink

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `ink.page` | query_bin | `{page}` → ink batch of all strokes | – | `error.page_not_found` |
| `ink.strokes` | query_bin | `{page, ids}` → ink batch of those ids still on the page | – | `error.page_not_found`; `payload_too_large`: `error.too_many_ids` |
| `ink.add` | command_bin | `{session, page, new_page?}` + ink batch → `Applied` | yes | `error.page_not_found`, `error.in_trash`, `error.batch_invalid`, `error.stroke_invalid`, `conflict`: `error.stroke_exists`, `error.page_elsewhere` |
| `ink.erase` | command_bin | `{session, page, remove}` + ink batch of pieces → `Applied` | yes | as add |
| `ink.transform` | command | `{session, page, ids, matrix}` → `Applied` | yes | `error.page_not_found`, `error.in_trash`, `bad_request`: `error.matrix_invalid` |
| `ink.restyle` | command | `{session, page, ids, colour?, width?}` → `Applied` | yes | as transform; `bad_request`: `error.style_empty`, `error.width_invalid` |
| `ink.move_to_page` | command | `{session, from, to, ids, matrix}` → `Applied` | yes | as transform; `bad_request`: `error.same_page`, `error.other_course`; `conflict`: `error.stroke_exists` |

- **`ink.add`** stores the records as they are; the core sets the author to the session's user (requests carry no author). With `new_page: {course, section}` and a page id that does not exist yet, the page is appended to the section in the same step. Adding an id that is already on the page with the same bytes changes nothing (a retry is harmless); other bytes under that id are `error.stroke_exists`. Records may carry a transform and a style (paste of a copied selection).
- **`ink.erase`** removes `remove` and adds the pieces of a precise erase, which have new ids and the parent's transform and style; one step. Whole-stroke erase and lasso delete send no pieces. Ids not on the page are skipped (another window erased them first).
- **`ink.transform`** sets each stroke's transform to `matrix` after its current one (lasso move and scale). **`ink.restyle`** overrides colour (`PenColour`: `{ink}` or `{highlighter}`) and width (0.01 units); the stroke bytes never change. Missing ids are skipped.
- **`ink.move_to_page`** ("Auf Seite verschieben…") moves strokes to another page of the same course with their ids, styles and authors, `matrix` after their transform, into the target's coordinates. One step over both pages.
- `Applied.pages` lists the new `rev` of every changed page. The session's engine already shows the change; it keeps `rev` to tell later events apart.

### 6.6 Undo and redo

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `edit.undo` | command | `{session}` → `UndoResult` | – | – |
| `edit.redo` | command | `{session}` → `UndoResult` | – | – |
| `edit.undo_state` | query | `{session}` → `UndoState {can_undo, can_redo}` | – | – |

`Location` says where to go: `{at: "library"}` when a course appeared or went to the trash, or was renamed; `{at: "course", course}` when a section appeared or went, or the paper changed; `{at: "page", course, section, page, rect?}` for ink (with the bounding box of the changed strokes in page units, to scroll into view) and for pages.

### 6.7 Preferences

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `prefs.get` | query | `{}` → `Prefs` | – | – |
| `prefs.set` | command | `PrefsSet` (only the fields to change) → `Prefs` | no | `bad_request`: `error.theme_unknown` (`theme`) |

`Prefs`: `appearance` (system, light, dark), `theme_light` and `theme_dark` (variant ids from `packages/design/generated/themes.json`, default `paigares-light` and `paigares-dark`), `language` (system, de, en), `pens` (four `PenPreset {tool, colour, width}`; defaults Füller in Tinte, gelber Marker, blauer Füller, feiner roter Kugelschreiber), `eraser {mode: stroke | precise, size: small | medium | large}`, `gestures {finger_taps, pinch_zoom, pen_buttons}`, `hand`, `finger_mode` (auto, on), `pen_helper` (auto, off) and `pen_seen`. Language, finger mode, pen helper and pen seen belong to the device (`device_kv`); the rest to the person (private document, synced later).

### 6.8 Trash

| Name | Kind | Request → response | Undo | Errors |
| --- | --- | --- | --- | --- |
| `trash.list` | query | `{}` → `Trash {items: TrashItem[]}`, newest first | – | – |
| `trash.restore` | command | `{session, target: TrashRef}` → `Restored {location, undo}` | yes | `conflict`: `error.not_in_trash` |
| `trash.purge` | command | `{session, targets}` → `Purged {items}` | no, irreversible | `conflict`: `error.not_in_trash` |
| `trash.empty` | command | `{session}` → `Purged {items}` | no, irreversible | – |

`TrashRef` is `{kind: "course", course}`, `{kind: "section", course, section}` or `{kind: "page", page}`. A `TrashItem` names what the UI shows ("Seite 4, Vorlesung 3, Theoretische Informatik"): `course_title`, `section`, `page_number`, `trashed_at` and `purge_at` (30 days later; the core purges due items when it starts and when the trash is listed). Restoring brings back any trashed course or section above the item, so it is reachable again. Purging a course or section deletes everything in it. Trashing is not destructive (`.ux-profile.md`): no dialog, a 10 s undo toast. Only purge and empty need a named confirmation.

## 7. Events

`Backend.events(topics, onEvent)`; `Topic` is `{topic: "library" | "prefs" | "trash" | "status"}`, `{topic: "course", course}`, `{topic: "page", page}` or `{topic: "session", session}`.

| Event (`type`) | Topic | Meaning |
| --- | --- | --- |
| `library_changed` | library | Reload `library.list` |
| `course_changed {course}` | course | Reload `course.get` or `page.list` |
| `ink_changed {session?, delta: InkDelta}` | page | Ink changed; skip if `session` is your own, else fetch `delta.upserted` with `ink.strokes` and drop `delta.removed` |
| `undo_changed {session, undo}` | session | Enable or disable Rückgängig and Wiederholen |
| `prefs_changed {prefs}` | prefs | Apply the preferences |
| `trash_changed` | trash | Reload `trash.list` |
| `save_failed {error}` | status | Saving failed (`storage_full`, I/O); the change stays in memory and the core retries; the UI shows it quietly |
| `saved` | status | Saving works again |

Events are hints to reload; a missed event is repaired by the next query. `rev` lets a screen drop an `ink.page` answer that is older than an event it already applied.

## 8. Error keys

`error.<code>` for every `ErrorCode`, plus: `error.unknown_command` (`command`), `error.bad_arguments` (`command`, `reason`), `error.session_unknown`, `error.course_not_found`, `error.section_not_found`, `error.page_not_found`, `error.in_trash`, `error.not_in_trash`, `error.title_empty`, `error.title_too_long` (`max`), `error.title_invalid`, `error.batch_invalid` (`reason`, `offset`), `error.stroke_invalid` (`index`, `reason`), `error.stroke_exists`, `error.page_elsewhere`, `error.too_many_ids`, `error.matrix_invalid`, `error.style_empty`, `error.width_invalid`, `error.same_page`, `error.other_course`, `error.theme_unknown` (`theme`). The UI translates them in `packages/i18n` (de, en).

## 9. Pen input

`packages/ink/src/input/source.ts` defines how the ink engine receives samples: `InputSource.attach(target, sink)` delivers `SampleBatch`es to `InputSink.batch`. A batch belongs to one pointer with one `kind` (pen, eraser, touch, mouse), one `phase` (down, move, up, hover, leave) and one `buttons` value; it holds float64 samples `x, y` (CSS px relative to the viewport), `pressure` (0 to 1, NaN when absent), `tiltX`, `tiltY` (degrees, NaN when absent) and `time` (ms on the `performance.now()` clock; never float32, which resolves only 1 ms after 2.3 h of uptime). Sources: `pointer` (DOM Pointer Events with coalesced and predicted events) and `gtk` (the Linux pen helper, batches at least every 8 ms over a Tauri Channel, wrapping the pointer source for touch and mouse; setting "Linux-Stifthelfer": Automatisch or Aus).

## 10. Code generation

`cargo xtask codegen` runs the `codegen` example of `paigares-model` with the `ts` feature (a separate build, so ts-rs never enters the normal workspace build), formats the output with the workspace's Prettier and writes `packages/api/src/generated/` (`types.ts`, `api.ts`, `index.ts`). `cargo xtask codegen --check` writes nothing and fails while a file differs, is missing, or is extra. It needs `pnpm install` first. Every type keeps its Rust doc comment; `Event` is called `ApiEvent` in TypeScript so it never shadows the DOM's `Event`.
