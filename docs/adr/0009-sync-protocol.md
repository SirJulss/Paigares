# ADR-0009: Sync protocol

**Status:** Proposed (decided after SP-TAILNET)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Devices sync through the home server, which they reach over Tailscale or WireGuard. 0.3 polled every 4, 15 and 30 seconds. Browsers must not lose strokes when the connection drops.

## Decision

- **Consistency:** AP, causal per document. Only accounts, tokens, rights and pairing are strongly consistent, on the server.
- **Connection:** one WSS per client next to REST: `/api/v1/sync` for apps with a 256-bit device token, `/api/v1/rpc` for browsers with a `__Host-` cookie or Tailscale identity.
- **Flow:** Hello → Welcome (`min_client`, server time); changes since a cursor; Join per document with a version vector; Updates with Ack, frames ≤ 256 KB. A ping every 60 s measures the clock offset. Connected clients get DocChanged for every document they may read.
- **Frames:** our own binary codec in `paigares-sync` (`wire.rs`): one tag byte, then the fields, integers as LEB128; every length is checked against the input before anything is read or allocated. Not loro-protocol 0.3.0, which has no Hello and Welcome with `min_client`, no cursor, no Ack and no parts of large batches, so it would need a second format beside it (owner's decision of 15 December 2026).
- **Rooms:** read rights to join, write rights for updates, 50 updates/s per connection. The server checks every batch on a fork: sizes, schema, decodable strokes, ≤ 500 items and ≤ 16 MiB per page, peer binding, the `ink_author` rules, no marks in pages.
- **Rebase on rejection:** validators are versioned with `protocol`. The server never rejects what an accepted client version produces; it raises `min_client` first. On `rejected`, `RoleChanged` or `Revoked`, the client replaces its replica with the server state and replays its difference under a new peer; what the role forbids becomes a conflict copy.
- **Partial replicas:** desktops hold everything. Phones hold the library, the private document, all course documents and the pages of the last 14 days or of pinned courses. Only confirmed data is evicted; `local_only` courses join no room.
- **Browsers:** an IndexedDB outbox for all commands, each with its UUIDv7 as idempotency key. It shows "Offline: 12 Änderungen warten", replays idempotently and warns on close.
- **Blobs:** Range downloads; uploads up to 4 MiB in one piece, resumable above. Only people who may read a referencing document may read a blob.
- **Presence** through Loro's ephemeral store, TTL 30 s.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-TAILNET (1 day) | A WebSocket through `tailscale serve` holds for 90 min; forged identity headers are rejected; relay p95 ≤ 5 s | Server-sent events plus POST; sign-in by code |

## Consequences

- Invariants I1 to I17 run as property tests (proptest with turmoil): 256 cases per PR, 100k nightly, 1M weekly.
- Budget row 11: p95 ≤ 2 s direct, ≤ 5 s through a relay.
- No polling; the server pushes changes.

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Sync, Server und Zusammenarbeit; Qualität › Tests und CI](../plan.md)
- [Architecture §6](../design/architecture.md)
- [Research: sync](../design/research/sync.md)
- [Review: engineering (B2, M7)](../design/reviews/engineering.md)
