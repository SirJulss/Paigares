# ADR-0019: Access control

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Anyone who can write to a CRDT can edit anything in it, so rights cannot live in one. Classmates share courses with different roles.

## Decision

- Rights are held by the server only, in SQLite. Roles per course: Besitzer, Kann bearbeiten, Kann ansehen; on top, a server-wide admin. Shared courses appear under "Mit mir geteilt".
- A page belongs to one course for life and inherits its role. The private document belongs to its person only.
- Only people who may read a document that references a blob may read the blob.
- Revoking rights needs a named confirmation. What the new role forbids becomes a private conflict copy in a course of the affected person; if there is none, Paigares creates one.
- Private stays private: marks, study history, name, student id and device settings.

## Consequences

- The server validates every batch on a fork (ADR-0009). Invariants I8, I15 and I16 cover rights, private fields and rebases.
- No end-to-end encryption in v1, so the server can read, search and recognise.

## Links

- [Plan: Was die App kann › Zusammenarbeit; Architektur › Sync, Server und Zusammenarbeit](../plan.md)
- [Architecture §4.7](../design/architecture.md)
- [Research: sync](../design/research/sync.md)
