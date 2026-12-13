# ADR-0038: Undo as a key journal over session replicas

**Status:** Accepted. Supersedes only the undo bullet of [ADR-0006](0006-crdt-and-doc-granularity.md) and answers the question that [ADR-0007](0007-one-core-per-runtime.md) leaves to it; the other criteria of SP-LORO stay open.

**Date:** 2026-12-13

**Deciders:** SirJulss and the build

## Context

ADR-0006 says "undo per origin on one replica", with "replicas per window" as the fallback of SP-LORO, and ADR-0007 leaves the choice to that spike. The plan and the contract of Test 1 (`docs/api/test1.md` §5) require one journal per window over all pages and courses, 200 steps, and invariant I10: undo never reverts what another window wrote last. The core of Test 1 had to choose before SP-LORO runs (as part of Test 2).

A Loro `UndoManager` is per document. The journal has to span documents (library, notebook, page), drop single keys when something is purged, and remove a created page only while it is empty. One manager per document cannot do that.

## Decision

- **A session is a replica.** Each window has its own copy of every document it edits, forked from the main replica on first use, under its own Loro peer. A command is written into the session replica; the update it exports is imported into the main replica, and the same bytes go to the store.
- **Undo is an own journal of keys** (`crates/core/src/journal.rs`). A step lists the keys a command wrote, each with the value before and after. Every field is a key of a root map, so a step is the same thing for ink, titles, paper and the trash.
- **A step goes back key by key**, and writes "before" only where all of this holds:
  1. the key still holds what the step wrote;
  2. the last Loro peer that wrote the key is the session's own;
  3. a created course, section or page goes only while it is empty;
  4. the page or course the key belongs to still exists, and a page comes back only into a section that still exists.

  Everything else is skipped. What was written becomes the step for the opposite direction. A step that changes nothing is dropped and the next one is tried.
- **Rule 2 is stricter than the contract's wording.** If another window writes the same value again, the key is that window's, and undo leaves it. The property test for I10 fails without the rule.
- **Where the UI goes after a page is gone:** the last page of its section. The mock answers the library; the mock and `docs/api/test1.md` follow the core.
- **Fields are plain values in root maps**, with a `trash` map per document, not nested containers. Two replicas that create the same derived key offline would otherwise create two containers, and Loro keeps one.

## Options considered

- **One `UndoManager` per session on one replica** (ADR-0006): the contract text assumed it; it cannot span documents or drop single keys.
- **A replica per window with Loro's `UndoManager` per document:** the SP-LORO fallback; it cannot remove a created page only while it is empty.
- **A key journal over session replicas** (chosen): the semantics of I10 are explicit and testable.

## Consequences

- The three bugs the property tests found (undo restoring ink onto a page whose creation another window had undone, the same for redo, and redo re-creating a page in a purged section) are fixed and pinned.
- SP-LORO still has to measure Loro itself (bytes per point, merge time, memory). If it fails, ADR-0006's fallback changes the container, not this journal.
- `docs/api/test1.md` §5 still names an `UndoManager`; it needs the sentence changed to this ADR.
- Loro's history is kept in full on desktop; shallow snapshots come with Android.

## Links

- [ADR-0006](0006-crdt-and-doc-granularity.md), [ADR-0007](0007-one-core-per-runtime.md)
- [`docs/core/README.md`](../core/README.md), [`docs/core/data-model.md`](../core/data-model.md), [`docs/api/test1.md`](../api/test1.md) §5
