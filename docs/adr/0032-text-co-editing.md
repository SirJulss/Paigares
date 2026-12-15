# ADR-0032: Text co-editing

**Status:** Accepted on 15 December 2026 for LoroText as the container (SP-LORO passed, see ADR-0006); the OT session is checked by its property test when typed text boxes are built

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Typed text boxes and code boxes can be edited by two people at the same time, while the UI keeps its own editor state.

## Decision

- Text lives as LoroText in the core.
- Between the UI and the core's replica runs a small OT session with one edit in flight against a base revision.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-LORO (4 days, shared with ADR-0006) | As in ADR-0006; the architecture's version of this spike also runs a property test of the OT text session | ADR-0006's fallback keeps Loro for typed text |

## Spike result (15 December 2026)

SP-LORO passed on R1 (numbers in [ADR-0006](0006-crdt-and-doc-granularity.md)), so Loro stays the container for typed text as well and the fallback is not needed. Typed text boxes and code boxes are not part of Test 2, so the property test of the OT text session (one edit in flight against a base revision, converging with concurrent LoroText edits) has not run yet. It runs with the first text box; if it fails, only the session changes, not the container.

## Consequences

- Text merges character by character, without dialogs.
- CodeMirror 6 and the typed text box share the same session.

## Action items

1. [x] Run the spike with its timebox; the code is in [`spikes/sp-loro/`](../../spikes/sp-loro/).
2. [x] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] With the first typed text box: the property test of the OT text session.

## Links

- [Plan: Architektur › Datenmodell und Speicher (items: text, code)](../plan.md)
- [Architecture §6.8, §14, §16 (S3)](../design/architecture.md)
- [Spike registry](../spikes.md)
