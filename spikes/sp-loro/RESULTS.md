# SP-LORO results: Loro 1.20 inside the core

15 December 2026, on R1: Intel Core i7-1365U (12 threads), 30 GB RAM, Samsung MZVL2512HDJD NVMe, Linux 7.3 (CachyOS), release build. Data on the NVMe (`target/sp-loro/data` in the worktree), not on tmpfs. Plan reference: Meilensteine, SP-LORO row; ADR-0006 and ADR-0032.

## How to run it again

```sh
cd spikes/sp-loro
CARGO_TARGET_DIR=../../target/sp-loro cargo run --release -- all "$PWD/../../target/sp-loro/data"
```

`Cargo.lock` is the workspace's lock file at the time of the run, so Loro resolves to the same versions as in the product. Each part runs in its own process (`all` starts them), so memory is measured without what writing the course left behind. The 10,000 convergence cases are the multi-device property in the workspace:

```sh
PROPTEST_CASES=10000 cargo test --release -p paigares-testkit --test sync_properties devices_converge
```

## The course

100 pages in 10 lectures, 22 lines of 9 synthetic words per page (`paigares_testkit::synth::page`): 19,800 strokes, 1,218,839 points, 61.6 points per stroke. Every stroke is one `ink.add` through the core into SQLite (`synchronous=FULL`), as the app writes it.

## Output

```
fsync of 4 KiB on this disk: n = 500, p50 5.20 ms, p95 5.87 ms, max 19.02 ms
save (ink.add until the WAL commit is synced): n = 19800, p50 5.88 ms, p95 7.19 ms, max 382.15 ms
course: 100 pages, 19800 strokes, 1218839 points (61.6 per stroke)
bytes per point: stroke format v1 4.41
bytes per point: Loro snapshot of every page 9.37 (111.5 KiB per page)
bytes per point: Loro updates of every page 5.44
bytes per point: SQLite file as written (one update per stroke, no snapshot yet) 7.53
bytes per point: SQLite file compacted to one history blob per document, vacuumed 5.62 (6.5 MiB)
bytes per point: SQLite file compacted to one snapshot blob per document, vacuumed 9.55 (11.1 MiB)
first page writable, database as written:      n = 15, p50 24.23 ms, p95 26.71 ms, max 26.72 ms
first page writable, history blobs:            n = 15, p50 20.91 ms, p95 24.47 ms, max 25.46 ms
first page writable, snapshots:                n = 15, p50 20.61 ms, p95 25.16 ms, max 25.40 ms
memory, as written:    100 pages with 19815 strokes loaded; 31.0 MiB growth, 34.4 MiB peak RSS
memory, history blobs: 100 pages with 19815 strokes loaded; 26.0 MiB growth, 29.3 MiB peak RSS
merge 2 x 500 strokes, plain Loro import: n = 10, p50 1.13 ms, p95 1.20 ms, max 1.20 ms
merge 2 x 500 strokes, core (check on a fork, import, save): n = 10, p50 8.69 ms, p95 9.67 ms, max 9.67 ms
```

"First page writable" is: open the core on the data directory, list the library, get the course, list the pages of the last lecture, load the ink of its first page, save one stroke on it. "As written" is after the core folded the 36 pages that left memory while the course was written (the 64 most recent ones still carry one update per stroke); before that change, with every page carrying its tail, the file was 8.64 B per point.

## Verdicts

| Criterion | Bar | Measured | Verdict |
| --- | --- | --- | --- |
| Bytes per point | ≤ 6 B | 5.62 B at rest with history blobs; 9.55 B with Loro snapshots | pass, with history blobs |
| First page writable, desktop | ≤ 300 ms | p95 24.5 ms | pass |
| First page writable, Android | ≤ 700 ms | no device | open |
| Core memory | ≤ 150 MB | 26 MiB growth, 29 MiB peak | pass |
| Merge 2 × 500 strokes | ≤ 200 ms | p95 9.7 ms | pass |
| Undo per origin | works | ADR-0038's key journal, core property I10 | pass |
| fsync p95 | ≤ 20 ms | 5.9 ms | pass |
| 10,000 property cases converge | all | 10,000 of 10,000, release, 779 s | pass |

## What changed in the product

- The core and the hub fold a document's tail into `ExportMode::all_updates()` instead of `ExportMode::Snapshot`: a snapshot carries the state and the history, so every stroke twice.
- A page that leaves memory is folded too, because a page of one lecture rarely reaches 500 updates.
