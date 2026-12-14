# Saving, crashes and recovery

Gate of Test 1 (plan, "Releases statt großem Wurf"): 100 `kill -9` lose at most the last stroke and corrupt nothing. Budget row 9: saving takes at most 50 ms at p95.

## What is guaranteed

- **A call that answered is on disk.** A command answers only after its SQLite transaction committed (WAL, `synchronous=FULL`: the commit syncs the log). `kill -9` after the answer loses nothing; a power cut loses at most the group that was being synced.
- **A call in flight is whole or absent.** Everything a group of calls changes is one transaction: the update of each document, the page summaries, new and deleted documents, device settings. A step over two pages (`ink.move_to_page`), a new page with its first stroke, a cut stroke with its pieces: all or nothing.
- **A stroke is never half there.** A stroke is one Loro commit (bytes, author, transform, style) and one row in `updates`.
- **Updates are only appended.** A snapshot (after 500 updates or 1 MiB of a document's tail) is written and the updates it covers are deleted in one transaction, after the group that crossed the threshold was saved and answered.
- **Memory never runs ahead of the disk.** If a save fails, the documents the group touched are dropped from memory and read again, journals are put back, and the calls answer `storage_full` or `internal`, both retryable. A retry with the same ids is safe: ids are the idempotency key.

## Recovery at the start

1. SQLite replays its write-ahead log when the database is opened.
2. The lock file `library.sqlite.lock` is taken; a second process gets an error instead of a second writer.
3. The catalogue is read. On the very first start the library and the private document are created in one transaction with the installation's ids.
4. The library and the private document are loaded and checked by the validators. If one fails, the core does not start: an empty library shown in place of a damaged one would invite the person to write into it.
5. Housekeeping, in a group of its own: documents no course of the library owns are deleted (an undone creation whose journal is gone), and courses whose 30 days in the trash are over are purged. Each course does the same for its pages and sections on its first use. If this cannot be saved it runs again at the next start.

Every other document is loaded and checked on first use. The journal of a session is memory only: after a restart every window starts with an empty journal.

## What fails how

| Failure | What happens | What the person sees |
| --- | --- | --- |
| `kill -9`, crash, out of memory | See above: resolved calls are there, the call in flight is whole or absent | The last stroke may be missing |
| Power cut | The same, for every group whose sync finished | At most the strokes of the last group |
| Disk full while saving | The group is taken back; `storage_full`, retryable | The UI keeps the stroke and retries |
| I/O error while saving | The group is taken back; `internal`, retryable | The same |
| Snapshot cannot be written | Event `save_failed` once; tried again after the document's next change; `saved` when it works | A quiet hint; nothing is lost, the tail just stays long |
| A command fails half-way inside the core | Its whole group is taken back and answers `internal` | A retry |
| A document fails its check on load | Calls that need it answer `internal`; other courses work | That page or course does not open (no repair yet) |
| The database is open in another process | The core does not start | The app does not start (the single-instance plugin normally prevents this) |
| The core's thread ends | Calls answer `unavailable` | The app is closing |

No call waits without bound: a group is cut after 64 calls or 20 ms, and the core never retries on its own, so a failing disk is not hammered.

## The kill harness

`crates/testkit/tests/crash.rs`, run by `cargo test -p paigares-testkit --test crash`. The test binary starts itself as a child on a data directory. The child writes through the core in a loop: strokes, new pages, whole and precise erases, moves to another page, transforms, undo and redo, new lectures, trash and restore. Before each call it reports the strokes that will appear and go, and after the answer that it resolved. The parent kills it with SIGKILL at a random moment, then:

- runs SQLite's `integrity_check`;
- opens the core (recovery) and reads every page, which runs the validators on every document;
- compares the ink of every page with the resolved calls, with or without the call in flight, never a part of it;
- checks that every stroke decodes, has its author, appears once, and that every page summary matches its ink.

The child uses early snapshots (24 updates) and keeps three pages in memory, so kills also land in compaction and reloads. Before the long run, a set of kills hits new data directories within 25 ms of their first start, each followed by a clean restart.

### Numbers

Measured on 13 December 2026 in the build container (4 vCPU, 15 GB RAM, virtual disk, debug build), while other builds ran on the same machine (load average 0.1 to 4).

| Run | Kills | Resolved calls | Resolved strokes lost | Damaged documents | Call in flight kept / lost whole |
| --- | --- | --- | --- | --- | --- |
| 1 to 3 (kill after 0.5 to 150 ms) | 3 × 100 | 1,284, 1,312, 1,267 | 0 | 0 | 9 / 69, 9 / 72, 11 / 71 |
| 4 (the same, longer) | 400 | 4,075 | 0 | 0 | 31 / 291 |
| 5 (kill after 0.5 to 400 ms) | 100 | 3,071 | 0 | 0 | 9 / 79 |
| 6 (with first-start kills) | 12 + 100 | 2,652 | 0 | 0 | 5 / 76 |

`kill -9` does not test the sync to the disk itself: the operating system survives and so does its page cache. Power cuts rest on SQLite's WAL with `synchronous=FULL` and are not simulated here.

## Budget rows 9 and 7

`cargo run --release -p paigares-testkit --example budgets -- --check` writes a course of 100 pages (10 lectures, 198 strokes per page, 19,800 strokes, 10.1 MiB) through the core, one `ink.add` per stroke, then opens it 15 times per case.

Measured on 13 December 2026, release build, same container, load average 4.1 before and 3.9 after (other agents were compiling). One fsync of 4 KiB on this disk: p50 0.13 ms, p95 0.22 ms.

| Row | Measure | p50 | p95 | p99 | max | Budget |
| --- | --- | --- | --- | --- | --- | --- |
| 9 | `ink.add` until durable, n = 19,800 | 0.20 ms | 0.32 ms | 0.59 ms | 6.26 ms | p95 ≤ 50 ms |
| 7 | Open the database, list library, course and pages, read the first page's ink, open a session, save one stroke (first lecture) | 4.87 ms | 5.03 ms | 5.44 ms | 5.44 ms | ≤ 300 ms |
| 7 | The same for the latest lecture | 5.36 ms | 6.68 ms | 7.52 ms | 7.52 ms | ≤ 300 ms |

Two limits of these numbers:

- The disk of the container syncs in about 0.1 ms. A laptop SSD needs 1 to 10 ms per sync, and each save is one sync. Row 9 on R1 is this table plus the SSD's sync time; it has to be measured there.
- Row 7 here is the core's share with a warm file cache. The UI's work (layout, the first tiles) and a cold cache come on top; the row as a whole is measured in the app.
