# ADR-0032: Text co-editing

**Status:** Proposed (decided after SP-LORO)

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

## Consequences

- Text merges character by character, without dialogs.
- CodeMirror 6 and the typed text box share the same session.

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Datenmodell und Speicher (items: text, code)](../plan.md)
- [Architecture §6.8, §14, §16 (S3)](../design/architecture.md)
- [Spike registry](../spikes.md)
