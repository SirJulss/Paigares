# ADR-0006: CRDT and doc granularity

**Status:** Accepted on 15 December 2026 (SP-LORO passed on R1 for the desktop; the Android row waits for SP-INK-ANDROID's device); the undo bullet is partly superseded by [ADR-0038](0038-undo-journal-and-session-replicas.md)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Offline-first editing on several devices and by several people needs merging without dialogs. Loro offers movable trees and lists, text, last-writer-wins maps, shallow snapshots, undo per origin and an ephemeral store. It is young, though, and its memory use at semester scale has not been measured.

## Decision

- Loro pinned to `=1.20.0`, hidden behind `paigares-doc` and `paigares-core`. Sync frames use our own codec in `paigares-sync`, not loro-protocol (owner's decision of 15 December 2026; see [ADR-0009](0009-sync-protocol.md)).
- Four document kinds:
  - LIBRARY per person: courses and the photo inbox;
  - NOTEBOOK per course, shared: meta with the learned slots, sections, page index, tray, cards;
  - PAGE, which belongs to one course for life: paper, background, ink, ink authors, transforms, styles, items, readings, corrections;
  - PRIVATE per person, never shared: preferences, identity, groups, marks, card state, reviews.
- A document's long update tail is folded into one blob of its whole history (`ExportMode::all_updates`), not a Loro snapshot, after 500 updates or 1 MiB, when a page leaves memory, and when the reader moves on to another page (`position.set`, sent with the pen up, never on the pen path; at most four pages per switch, the longest tails first). Free pages of the database go back to the file system at that moment (`auto_vacuum=INCREMENTAL`, `incremental_vacuum` from 1 MiB of free pages; a database of an earlier version is switched there only when its file system has room for two copies). SP-LORO below.
- Additive fields keep the schema version. Breaking changes get idempotent migrations; documents that are too new open read-only. Every Loro upgrade first passes the doc-zoo test.
- Undo per origin on one replica: one journal per window across all pages, 200 steps, own changes only.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-LORO (4 days) | A 100-page course: ≤ 6 bytes per point; first page writable ≤ 300 ms on desktop and ≤ 700 ms on Android; core ≤ 150 MB; merging 2 × 500 strokes ≤ 200 ms; undo per origin; fsync p95 ≤ 20 ms; 10,000 property cases converge | Strokes in an own append-only set (0.3's logic), Loro for the rest; replicas per window; `synchronous=NORMAL` with an fsync every 2 s |

## Spike result (15 December 2026)

Measured on R1 (Intel i7-1365U, 30 GB RAM, Samsung NVMe, Linux 7.3, release build) with [`spikes/sp-loro/`](../../spikes/sp-loro/): a synthetic course of 100 pages in 10 lectures, 22 lines of 9 words per page, 19,800 strokes and 1,218,839 points (61.6 per stroke), written through the core into SQLite one `ink.add` per stroke, with a `position.set` after the first stroke of every page as the editor sends it. Raw output in [`spikes/sp-loro/RESULTS.md`](../../spikes/sp-loro/RESULTS.md). Remeasured after the review of 15 December 2026: the first run met the bytes bar only in a copy that a tool had folded and vacuumed, not in the state the product leaves.

| Criterion | Bar | Measured | |
| --- | --- | --- | --- |
| Bytes per point, 100-page course | ≤ 6 B | 5.70 B in the product's own state: the SQLite file as the core leaves it after the course and closing, no tool run (6.6 MiB); the stroke format alone is 4.41 B | pass |
| First page writable, desktop | ≤ 300 ms | p95 30.7 ms (open, library, course, page list, ink, one stroke saved; 15 runs) | pass |
| First page writable, Android | ≤ 700 ms | not measured: no Android device (decision of 15 December 2026); runs with SP-INK-ANDROID | open |
| Core memory | ≤ 150 MB | 26.5 MiB growth, 29.9 MiB peak RSS with all 100 pages loaded | pass |
| Merge 2 × 500 strokes | ≤ 200 ms | p95 9.5 ms in the core (check on a fork, import, save, events); Loro's import alone 1.2 ms | pass |
| Undo per origin | works | the key journal of ADR-0038, covered by the core's property tests (I10) | pass |
| fsync p95 | ≤ 20 ms | 5.9 ms (4 KiB `fdatasync`, 500 runs); a whole save with the WAL commit p95 7.5 ms | pass |
| 10,000 property cases converge | all | 10,000 random cases of 2 to 5 devices and a hub, with lost, doubled and reordered frames, partitions, restarts, killed saves and skewed clocks, and after the review also small change pages, batches of many parts, a tight rate, a hub that rejects batches, devices paired with data and hub restores from a backup (`crates/testkit/tests/sync_properties.rs`, release, 468 s), all converged with I1 to I5 and I12 holding; every case the runs found is a regression test | pass |

What the spike changed: a Loro snapshot holds the state and the history, so every stroke twice; at rest it costs 9.57 B per point and fails the bar. The history alone (5.44 B per point in Loro, 5.63 B in a folded and vacuumed copy) passes and opens as fast (p95 28.5 ms against 28.9 ms). Pages of one lecture rarely reach 500 updates, and folding only at cache eviction left the 64 most recent pages unfolded (7.53 B per point). So the core also folds every page the reader left when `position.set` names another page, and gives free pages back then: a page switch costs p95 16.4 ms with the fold (it is never on the pen path), and the course then rests at 5.70 B per point with only its last page unfolded. Folding all 64 pages in memory at once took 565 ms, so one switch folds at most four (p95 52.6 ms in that worst case) and the next switches the rest. The fallback (an own append-only set for strokes) is not needed.

## Consequences

- Merging needs no dialog (invariants I1 to I4). Marks and review history never enter shared documents (I15).
- Pinning Loro makes every upgrade a deliberate, tested step.
- If the fallback wins, the stroke format (ADR-0004) stays and only its container changes; ADR-0008's durability setting and ADR-0007's session model change with it.

## Action items

1. [x] Run the spike with its timebox; keep the raw data in the spike PR ([`spikes/sp-loro/`](../../spikes/sp-loro/)).
2. [x] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [x] The fallback did not win; ADR-0004, ADR-0007 and ADR-0008 stay as they are.
4. [ ] Measure "first page writable" on Android with SP-INK-ANDROID's device.

## Links

- [Plan: Architektur › Datenmodell und Speicher; Meilensteine (SP-LORO)](../plan.md)
- [Architecture §4.2, §4.9, §6, §16 (S3)](../design/architecture.md)
- [Research: sync](../design/research/sync.md)
- [Spike registry](../spikes.md)
