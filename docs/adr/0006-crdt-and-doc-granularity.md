# ADR-0006: CRDT and doc granularity

**Status:** Proposed (decided after SP-LORO, which runs as part of Test 2); the undo bullet is partly superseded by [ADR-0038](0038-undo-journal-and-session-replicas.md)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Offline-first editing on several devices and by several people needs merging without dialogs. Loro offers movable trees and lists, text, last-writer-wins maps, shallow snapshots, undo per origin and an ephemeral store. It is young, though, and its memory use at semester scale has not been measured.

## Decision

- Loro pinned to `=1.20.0` with loro-protocol 0.3.0, hidden behind `paigares-doc` and `paigares-core`.
- Four document kinds:
  - LIBRARY per person: courses and the photo inbox;
  - NOTEBOOK per course, shared: meta with the learned slots, sections, page index, tray, cards;
  - PAGE, which belongs to one course for life: paper, background, ink, ink authors, transforms, styles, items, readings, corrections;
  - PRIVATE per person, never shared: preferences, identity, groups, marks, card state, reviews.
- Additive fields keep the schema version. Breaking changes get idempotent migrations; documents that are too new open read-only. Every Loro upgrade first passes the doc-zoo test.
- Undo per origin on one replica: one journal per window across all pages, 200 steps, own changes only.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-LORO (4 days) | A 100-page course: ≤ 6 bytes per point; first page writable ≤ 300 ms on desktop and ≤ 700 ms on Android; core ≤ 150 MB; merging 2 × 500 strokes ≤ 200 ms; undo per origin; fsync p95 ≤ 20 ms; 10,000 property cases converge | Strokes in an own append-only set (0.3's logic), Loro for the rest; replicas per window; `synchronous=NORMAL` with an fsync every 2 s |

## Consequences

- Merging needs no dialog (invariants I1 to I4). Marks and review history never enter shared documents (I15).
- Pinning Loro makes every upgrade a deliberate, tested step.
- If the fallback wins, the stroke format (ADR-0004) stays and only its container changes; ADR-0008's durability setting and ADR-0007's session model change with it.

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Datenmodell und Speicher; Meilensteine (SP-LORO)](../plan.md)
- [Architecture §4.2, §4.9, §6, §16 (S3)](../design/architecture.md)
- [Research: sync](../design/research/sync.md)
- [Spike registry](../spikes.md)
