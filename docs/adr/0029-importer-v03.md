# ADR-0029: 0.3 importer

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The owner's notes from 0.3 have to come over without changing 0.3, and importing on two devices must not duplicate anything.

## Decision

`paigares import-v03 <dir>`, also offered as a row in the app's empty state ("Notizen aus Paigares 0.3 übernehmen", shown only when `~/Paigares` exists).

- It reads `~/Paigares/<slug>/` with its trash folders and the data folder of a 0.3 hub. It never writes to 0.3.
- Ids are deterministic: UUIDv8 from BLAKE3 key derivation over length-prefixed parts (slug, page id, stroke id and, for a 0.3 stroke longer than 65,535 points that becomes several v1 strokes, the part's index); the library entry and the section "Importiert" have fixed keys. A test pins the derived values, because a change would duplicate notebooks on re-import.
- Mapping: points become v1 strokes with duration 0; hex colours become the nearest ink id, and teal stays id 6; `results` and `overrides` become hints that fill the matching region without a model.
- Importing again changes nothing and reports the counts.

## Consequences

- Two devices that import the same data produce the same documents.
- Acceptance comes in steps: strokes in M2, readings in M3, the owner's full data in M8 with equal counts.

## Links

- [Plan: Übernahme aus 0.3](../plan.md)
- [Architecture §15](../design/architecture.md)
- [Research: current](../design/research/current.md)
