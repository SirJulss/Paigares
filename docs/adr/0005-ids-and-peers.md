# ADR-0005: Ids and peers

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

In 0.3, two windows shared a stroke-id counter and overwrote each other's ink. Two devices working offline must not create the same lecture or card twice, and must not read the same line twice.

## Decision

- UUIDv7 in Crockford base32 for everything a person creates.
- Fixed ids for what Paigares creates by itself: a lecture in a learned slot is BLAKE3(course ‖ date ‖ slot ‖ kind); a card is hash(course, anchor); a 0.3 import is UUIDv8; the example course derives from `example-de` or `example-en`; the first page of a lecture is BLAKE3(lecture ‖ 1), and every further page exists only from its first stroke.
- The region hash is BLAKE3 over kind, language, crop rule and the sorted stroke ids with their transform, the same on every machine.
- Loro peers are random 64-bit values per replica and process start, never stored. The server binds a new peer to user and device at its first change and rejects batches from foreign peers.
- Last-writer-wins orders by Lamport clock, never by wall clock.

## Consequences

- No device numbering and no counters, so no device limit and no reused ids (invariant I5).
- Automatic structure appears exactly once on all replicas (I6), and two readers deduplicate by key.
- Attribution comes from `peers` and `ink_author`, which the server checks (ADR-0009).

## Links

- [Plan: Architektur › Datenmodell und Speicher](../plan.md)
- [Architecture §4.1](../design/architecture.md)
- [Review: engineering (B3)](../design/reviews/engineering.md)
