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
- A document's long update tail is folded into one blob of its whole history (`ExportMode::all_updates`), not a Loro snapshot, after 500 updates or 1 MiB and when a page leaves memory (SP-LORO below).
- Additive fields keep the schema version. Breaking changes get idempotent migrations; documents that are too new open read-only. Every Loro upgrade first passes the doc-zoo test.
- Undo per origin on one replica: one journal per window across all pages, 200 steps, own changes only.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-LORO (4 days) | A 100-page course: ≤ 6 bytes per point; first page writable ≤ 300 ms on desktop and ≤ 700 ms on Android; core ≤ 150 MB; merging 2 × 500 strokes ≤ 200 ms; undo per origin; fsync p95 ≤ 20 ms; 10,000 property cases converge | Strokes in an own append-only set (0.3's logic), Loro for the rest; replicas per window; `synchronous=NORMAL` with an fsync every 2 s |

## Spike result (15 December 2026)

Measured on R1 (Intel i7-1365U, 30 GB RAM, Samsung NVMe, Linux 7.3, release build) with [`spikes/sp-loro/`](../../spikes/sp-loro/): a synthetic course of 100 pages in 10 lectures, 22 lines of 9 words per page, 19,800 strokes and 1,218,839 points (61.6 per stroke), written through the core into SQLite one `ink.add` per stroke. Raw output in [`spikes/sp-loro/RESULTS.md`](../../spikes/sp-loro/RESULTS.md).

| Criterion | Bar | Measured | |
| --- | --- | --- | --- |
| Bytes per point, 100-page course | ≤ 6 B | 5.62 B at rest (SQLite file, every document folded into one history blob, vacuumed); the stroke format alone is 4.41 B | pass |
| First page writable, desktop | ≤ 300 ms | p95 24.5 ms (open, library, course, page list, ink, one stroke saved; 15 runs) | pass |
| First page writable, Android | ≤ 700 ms | not measured: no Android device (decision of 15 December 2026); runs with SP-INK-ANDROID | open |
| Core memory | ≤ 150 MB | 26 MiB growth, 29 MiB peak RSS with all 100 pages loaded | pass |
| Merge 2 × 500 strokes | ≤ 200 ms | p95 9.7 ms in the core (check on a fork, import, save, events); Loro's import alone 1.2 ms | pass |
| Undo per origin | works | the key journal of ADR-0038, covered by the core's property tests (I10) | pass |
| fsync p95 | ≤ 20 ms | 5.9 ms (4 KiB `fdatasync`, 500 runs); a whole save with the WAL commit p95 7.2 ms | pass |
| 10,000 property cases converge | all | 10,000 random cases of 2 to 5 devices and a hub, with lost, doubled and reordered frames, partitions, restarts, killed saves and skewed clocks (`crates/testkit/tests/sync_properties.rs`, release, 779 s), all converged with I1 to I5 and I12 holding; the two cases the first runs found are regression tests | pass |

What the spike changed: a Loro snapshot holds the state and the history, so every stroke twice; at rest it costs 9.55 B per point and fails the bar. The history alone (5.44 B per point in Loro, 5.62 B with SQLite) passes and opens as fast (p95 24.5 ms against 25.2 ms) with less memory (26 MiB against 31 MiB). Pages of one lecture rarely reach 500 updates, so a page is also folded when it leaves memory; a course as written, with 64 pages still in memory and unfolded, is 7.53 B per point until they are folded. The fallback (an own append-only set for strokes) is not needed.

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
