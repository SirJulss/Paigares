# SP-LORO results: Loro 1.20 inside the core

15 December 2026, on R1: Intel Core i7-1365U (12 threads), 30 GB RAM, Samsung MZVL2512HDJD NVMe, Linux 7.3 (CachyOS), release build. Data on the NVMe (`target/sp-loro/data` in the worktree), not on tmpfs. Plan reference: Meilensteine, SP-LORO row; ADR-0006 and ADR-0032.

## How to run it again

```sh
cd spikes/sp-loro
CARGO_TARGET_DIR=../../target/sp-loro cargo run --release -- all "$PWD/../../target/sp-loro/data"
```

`Cargo.lock` is the workspace's lock file at the time of the run, so Loro resolves to the same versions as in the product. Each part runs in its own process (`all` starts them), so memory is measured without what writing the course left behind. The 10,000 convergence cases are the multi-device property in the workspace:

```sh
SYNC_CASES=10000 cargo test --release -p paigares-testkit --test sync_properties devices_converge
```

## The course

100 pages in 10 lectures, 22 lines of 9 synthetic words per page (`paigares_testkit::synth::page`): 19,800 strokes, 1,218,839 points, 61.6 points per stroke. Every stroke is one `ink.add` through the core into SQLite (`synchronous=FULL`), as the app writes it.

## Output

Second run, after the review of 15 December 2026: the course now sends `position.set` after the first stroke of every page, as the editor does, and the core folds the page left behind then. The bytes are those of the product's own state, with no tool run on the file. (The first run had met the bar only in a copy folded and vacuumed by the spike; the product left 7.53 B per point.)

```
fsync of 4 KiB on this disk: n = 500, p50 5.40 ms, p95 5.94 ms, max 11.39 ms
save (ink.add until the WAL commit is synced): n = 19800, p50 6.67 ms, p95 7.50 ms, max 20.24 ms
page switch (position.set: saves the place, folds the page left, frees pages): n = 100, p50 14.00 ms, p95 16.36 ms, max 29.67 ms
course: 100 pages, 19800 strokes, 1218839 points (61.6 per stroke)
bytes per point: stroke format v1 4.41
bytes per point: Loro snapshot of every page 9.37 (111.5 KiB per page)
bytes per point: Loro updates of every page 5.44
bytes per point: the product's own state after the course (SQLite file after the app closed, no tool run) 5.70 (6.6 MiB)
bytes per point: SQLite file compacted to one history blob per document, vacuumed 5.63 (6.5 MiB)
bytes per point: SQLite file compacted to one snapshot blob per document, vacuumed 9.57 (11.1 MiB)
first page writable, database as the product left it: n = 15, p50 28.41 ms, p95 30.65 ms, max 35.11 ms
first page writable, history blobs:                  n = 15, p50 27.47 ms, p95 28.50 ms, max 29.68 ms
first page writable, snapshots:                      n = 15, p50 28.28 ms, p95 28.94 ms, max 30.27 ms
memory, as left:       100 pages with 19815 strokes loaded; 26.5 MiB growth, 29.9 MiB peak RSS
memory, history blobs: 100 pages with 19815 strokes loaded; 26.2 MiB growth, 29.6 MiB peak RSS
merge 2 x 500 strokes, plain Loro import: n = 10, p50 1.11 ms, p95 1.20 ms, max 1.20 ms
merge 2 x 500 strokes, core (check on a fork, import, save): n = 10, p50 8.56 ms, p95 9.47 ms, max 9.47 ms
position.set with all 64 pages in memory unfolded (218 strokes each), folding all 64: n = 10, p50 549.14 ms, p95 565.30 ms
position.set with all 64 pages in memory unfolded (218 strokes each; it folds the 4 longest tails): n = 10, p50 39.24 ms, p95 52.64 ms, max 52.64 ms
```

"First page writable" is: open the core on the data directory, list the library, get the course, list the pages of the last lecture, load the ink of its first page, save one stroke on it.

## Verdicts

| Criterion | Bar | Measured | Verdict |
| --- | --- | --- | --- |
| Bytes per point | ≤ 6 B | 5.70 B in the product's own state; 9.57 B with Loro snapshots | pass, with history blobs and folding on page switch |
| First page writable, desktop | ≤ 300 ms | p95 30.7 ms | pass |
| First page writable, Android | ≤ 700 ms | no device | open |
| Core memory | ≤ 150 MB | 26.5 MiB growth, 29.9 MiB peak | pass |
| Merge 2 × 500 strokes | ≤ 200 ms | p95 9.5 ms | pass |
| Undo per origin | works | ADR-0038's key journal, core property I10 | pass |
| fsync p95 | ≤ 20 ms | 5.9 ms | pass |
| 10,000 property cases converge | all | 10,000 of 10,000, release, 468 s (after the review, with the simulator's knobs and hub restores) | pass |

## What changed in the product

- The core and the hub fold a document's tail into `ExportMode::all_updates()` instead of `ExportMode::Snapshot`: a snapshot carries the state and the history, so every stroke twice.
- A page that leaves memory is folded too, because a page of one lecture rarely reaches 500 updates.
- A page the reader left is folded when `position.set` names another page, and free pages go back to the file system then (`auto_vacuum=INCREMENTAL`). A page switch costs p95 16.4 ms with it, never on the pen path.
- Worst case (`sp-loro fold`, on a copy of the course): all 64 pages in memory full and unfolded. Folding all of them in one `position.set` took p95 565 ms, so one switch folds at most four, the longest tails first: p95 52.6 ms.
