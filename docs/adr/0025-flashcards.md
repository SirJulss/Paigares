# ADR-0025: Flashcards

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The owner chose flashcards for v1. Cards have to survive offline review on several devices and sharing within a course.

## Decision

- Card id = hash(course, anchor). Suggestions come from definitions, theorems and ★ formulas; they are derived, never stored. Lasso → Karte creates own cards with gaps.
- The content lives shared in the course document; each person's state (learn, skip, hide) is private.
- Scheduling with `fsrs` 7.0.0 (BSD-3-Clause): target retention 0.90, 20 new cards per day. Ratings are appended as events in the private document and merged as a union.
- Review on the phone: "Antwort zeigen" across the full width, then "Nochmal" (FSRS 1) or "Gewusst" (FSRS 3), each at least 56 px.

## Consequences

- No rating is lost offline or in parallel (invariant I11), and two accepted suggestions give one card.
- Budget row 18 (card session start ≤ 300 ms).
- "Schwer" and "Einfach" could come in v1.1 as a setting, after usability test 2.

## Links

- [Plan: Was die App kann › Karteikarten](../plan.md)
- [Architecture §4.6, §14](../design/architecture.md)
- [Research: extras](../design/research/extras.md)
