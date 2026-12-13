# ADR-0026: Anki export

**Status:** Accepted (ships in v1.1)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Students who already use Anki want their cards there. genanki-rs had its last release in 2023.

## Decision

- An own `.apkg` writer: a zip with an SQLite collection written through rusqlite.
- Note types Basic and Cloze; GUID = hash(course, card), so exporting again updates cards instead of duplicating them; maths as `\(…\)`, with `}}` escaped inside clozes.
- The export ships in v1.1. Stable card ids exist from v1 (ADR-0025).

## Consequences

- No extra dependency.
- Golden tests cover the format when it ships.

## Links

- [Plan: Umfang (v1.1 rows)](../plan.md)
- [Architecture §9, §14](../design/architecture.md)
- [Research: extras](../design/research/extras.md)
- [Research: stem](../design/research/stem.md)
