# ADR-0011: Readings as data

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

0.3 kept recognition results in caches keyed by PNG bytes and lost corrections whenever any stroke changed, because they were keyed by 32-bit FNV hashes. Any machine should be able to read, and switching server modes should move nothing.

## Decision

- Readings are synced data in the page document: key `"<region hash>/<model>"`, value ReadingV1 (text, confidence, alternatives, model, kernel, by, at).
- Corrections are synced data: key `"<op>:<anchor>:<CorrectionId>"` with payload, author and time. They anchor to area (≥ 50 % overlap) and stroke ids; when the ink changes, they stay and carry a hint.
- No machine overwrites a correction. Re-readings land in the check list and can be undone. If two people correct the same block at once, the newer correction wins and the other becomes an alternative.
- Uncertainty comes from the token probabilities (`n_probs: 5`, threshold 0.75, calibrated on the golden set; 0.80 since 24 December 2026, see [ADR-0013](0013-model-roster-and-licences.md)).
- A client with an older kernel writes no readings. CI measures how many regions change when the kernel changes: at most 5 % per release, otherwise they are re-read in idle time.
- Readings without a matching region are dropped after 30 days. Gate: the doc zoo grows at most 1.2x per model upgrade.

## Consequences

- Two devices never read one line twice; a reading counts only with a matching hash (invariant I9).
- Unread blocks export as vector ink.

## Links

- [Plan: Was die App kann › Erkennen und Korrigieren; Architektur › Erkennung, Satz und Export](../plan.md)
- [Architecture §4.5](../design/architecture.md)
- [Research: recognition](../design/research/recognition.md)
- [Research: current](../design/research/current.md)
