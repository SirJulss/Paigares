# The core for Test 1

How `crates/doc`, `crates/store`, `crates/core`, `crates/app` and the harnesses in `crates/testkit` implement the contract of `docs/api/test1.md`. The plan (`docs/plan.md`) decides; this file says how the build follows it and where it had to choose.

| File | What |
| --- | --- |
| `data-model.md` | Every field this build writes into the four Loro documents and into SQLite |
| `crash-safety.md` | Saving, recovery, what fails how, the kill harness and its numbers, budget rows 7 and 9 |

## Where things are

| Path | What |
| --- | --- |
| `crates/doc/src/{library,notebook,page,private}.rs` | Typed access to the four document kinds |
| `crates/doc/src/validate.rs` | `check_doc` (a whole document) and `check_update` (an update on a fork) |
| `crates/store/src/docs.rs` | SQLite: catalogue, append-only updates, snapshots, one transaction per group |
| `crates/core/src/engine/` | Main replicas, session replicas, groups, events (`mod.rs`); queries (`read.rs`); courses, sections, pages, trash, preferences (`write.rs`); ink (`ink.rs`); undo and redo (`undo.rs`) |
| `crates/core/src/journal.rs` | The undo journal of a session |
| `crates/core/src/handle.rs` | `CoreHandle`: the core on its own thread, group commit |
| `crates/core/src/backing.rs`, `native.rs` | The storage seam: memory (tests, later the browser) and SQLite |
| `crates/app/src/lib.rs` | The Tauri commands `call`, `call_bin`, `subscribe`, `unsubscribe` |
| `crates/core/tests/contract.rs` | The contract, operation by operation |
| `crates/core/tests/properties.rs` | Property tests: restarts, I4, I5, I10, I12 |
| `crates/testkit/tests/crash.rs` | The kill harness |
| `crates/testkit/examples/budgets.rs` | Budget rows 9 and 7 on a synthetic 100-page course |

## A command, step by step

`ink.add` from pen-up to the answer:

1. The UI calls `call_bin` with a call frame. The Tauri command decodes nothing but the frame, queues the call on the core's thread and awaits the answer. The main thread and the WebView never wait for the disk.
2. The core's thread takes every call that is waiting (at most 64, for at most 20 ms) as one group.
3. The handler checks the request against the main replicas: the page, the batch, each stroke with `paigares_ink::decode`, ids that are already taken.
4. It writes into the session's replica of the page. A session (a window) has its own copy of every document it edits, under its own Loro peer. The copy is forked from the main replica on first use and brought up to date before each command.
5. The session replica commits once. The update it exports is imported into the main replica, and the same bytes are queued for the store, together with the page's new summary (change counter, stroke count, lowest ink point).
6. The step (the keys written, with the values before and after) joins the session's journal.
7. At the end of the group, everything queued goes to SQLite in one transaction. Only then do answers and events leave the core. A `search.find` that follows changes in its group ends the group first and starts the next one, because the search index on disk follows a change when its group is saved.
8. If the transaction fails, the group never happened: the documents it touched are dropped from memory and read again from disk, the journals are put back, and every call of the group answers `storage_full` or `internal` (both retryable). The UI keeps the stroke and retries with the same ids.

Commands outside the journal (`prefs.set`, `position.set`, purging) write to the main replica directly, under the main replica's own peer.

## Undo and redo

One journal per session over all documents, 200 steps (`journal.rs`). A step lists the keys a command wrote, each with the value before and after. Because every field is a key of a root map (`data-model.md`), a step is the same thing for ink, titles, paper and the trash.

Taking a step back writes "before" into a key only where all of this holds (`engine/undo.rs`):

1. the key still holds what the step wrote;
2. the last Loro peer that wrote the key is the session's own;
3. a created course, section or page goes only while it is empty;
4. the page or course the key belongs to still exists, and a page comes back only into a section that still exists.

Everything else is skipped. What was actually written becomes the step for the opposite direction. A step that changes nothing is dropped and the next one is tried. The scroll target comes from the applied changes: library, course, or page with the box around the changed strokes.

Rule 2 is stricter than the contract's wording ("still holds the value the step wrote"): if another window writes the same value again, the key is that window's, and undo leaves it. The property test for I10 fails without it.

## Decisions taken here

These are choices where the plan is silent or the documents differ. Each needs a line in the plan's "Entscheidungen beim Bau" (see the requests in the build report).

| Topic | Choice | Why |
| --- | --- | --- |
| Document layout | The plan's maps (`courses`, `sections`, `page_index`), not the trees of architecture §4.2 | The plan decides |
| Fields | Plain values in root maps, no nested containers | Two replicas that create the same key offline (the first page of a section has a derived id) would create two containers, and Loro keeps one |
| Trash | Its own map per document (`trash`): courses in the library, sections and pages in the course | A rename and a trip to the trash never overwrite each other; a course's trash flag belongs to the person |
| Undo | An own journal of keys, not Loro's `UndoManager` | The journal spans documents, drops single keys when something is purged, and removes a created page only while it is empty; a per-document stack cannot do that |
| `docs` table | Architecture §5.1 plus `seq`, `tail_n`, `tail_bytes`, `rev`, `strokes`, `ink_bottom`; snapshot as the last column | Lists and the 100-page budget must not load pages |
| `synchronous` | `FULL`, as the plan says | Architecture §5.1 sketches `NORMAL`; the plan decides |
| One process per database | A lock file next to the database | The catalogue is in memory; a second writer would lose updates |
| Group commit | Calls that queue up while a group is saved form the next group; no added delay | A single writer gains nothing from waiting, and nothing waits longer than a group lasts |
| Themes | `prefs.set` checks the shape of a theme id, not `themes.json` | The core does not ship the UI's generated files; the UI falls back to the house theme for an id it does not know |
| Undo location after a page is gone | The last page of its section (the mock answers the library) | The UI shows the empty page that stands for the removed one right there |

## What is not here yet

- Sync, the server role beyond `capabilities`, search, recognition, export: later releases.
- `core --features web` builds for wasm32 with the memory backing only; OPFS storage comes with the offline web app.
- Loro's history is kept in full (desktop). Shallow snapshots for phones come with Android.
- A document that fails its check on load makes its calls answer `internal`; there is no repair path and no UI text for it yet.

## Commands

```sh
cargo test -p paigares-doc -p paigares-store -p paigares-core
cargo test -p paigares-testkit --test crash            # 100 kills; PAIGARES_KILL_RUNS=400 for more
CORE_CASES=3000 cargo test -p paigares-core --test properties    # fixed 256 without; PROPTEST_CASES does not scale them
cargo run --release -p paigares-testkit --example budgets -- --check
cargo test -p paigares-app                             # the four commands over the mock runtime
cargo build --target wasm32-unknown-unknown -p paigares-core --no-default-features --features web
```
