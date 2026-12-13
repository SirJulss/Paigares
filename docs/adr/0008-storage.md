# ADR-0008: Storage

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

0.3 wrote one JSON file per page with 6 to 7 fsyncs per save. Now a hard kill may lose at most the last stroke and a power cut at most one batch (budget row 9).

## Decision

- One SQLite database per replica (rusqlite 0.44.0 `bundled`, SQLite 3.55.0): WAL with `synchronous=FULL` and group commit within 50 ms, and FTS5 with trigrams for search, built on 0.3's `search.rs`. The server adds users, devices, invitations, access rights and peers.
- Blobs live under their BLAKE3 hash and are verified while streaming. Phones keep a 2 GiB LRU and delete a blob only after the server has confirmed it in a backup.
- Upkeep: a snapshot after 500 updates or 1 MiB; phones keep 30 days of history; the server holds at most 256 loaded documents or 128 MiB; readings without a matching region are dropped after 30 days.
- Backup: `paigares backup` (VACUUM INTO, blobs, manifest; keeps 7 daily, 4 weekly and 6 monthly copies), `restore`, and `verify`, which exits non-zero on any error. After 7 days without a backup a warning appears.

## Options considered

- **SQLite** (chosen): one transactional file per replica with built-in full-text search.
- **A key-value store plus a separate search index:** two stores to keep consistent.
- **Files per page** (0.3): slow and fragile.

## Consequences

- One file per replica is easy to back up and to verify (invariants I12, I14, I17).
- `synchronous=FULL` costs fsync time. SP-LORO measures it; its fallback (`NORMAL` with an fsync every 2 s) would amend this ADR.
- Derived tables (search index, caches, jobs) are rebuilt, never migrated.

## Links

- [Plan: Architektur › Datenmodell und Speicher](../plan.md)
- [Architecture §5](../design/architecture.md)
- [Research: stack](../design/research/stack.md)
- [Research: quality](../design/research/quality.md)
