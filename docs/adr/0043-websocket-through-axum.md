# ADR-0043: The sync WebSocket through axum's `ws` feature

**Status:** Accepted

**Date:** 2026-12-19

**Deciders:** SirJulss and the build

## Context

ADR-0009 puts device sync on one WebSocket per client at `/api/v1/sync`. The frames and the state machines exist without sockets in `paigares-sync` (pull request #32); the server needs the WebSocket itself: the HTTP upgrade, framing, masking, ping and close handling. The server already uses axum 0.8.

## Decision

- `paigares-server` turns on axum's `ws` feature. It brings `tokio-tungstenite` 0.29 with `tungstenite`, `sha1` and `base64`; `data-encoding`, `httparse` and `utf-8` come with them.
- The server's sync test uses `tokio-tungstenite` directly as its client (a dev-dependency, the same version axum uses, so no crate is added twice) and `futures-util` (already in the tree through axum) for `next` and `send` on the stream.
- Messages are binary and at most 256 KiB (`MAX_FRAME_BYTES`), set on the upgrade with `max_message_size` and `max_frame_size`; text messages end the connection.

## Options considered

- **axum `ws`** (chosen): the upgrade runs in the router we already have, with the same extractors for the device token and the same error envelope.
- **`tokio-tungstenite` beside axum, upgrade by hand:** the same crates, plus our own upgrade code to maintain.
- **Our own WebSocket code:** RFC 6455 framing, masking and close rules are easy to get subtly wrong, and every mistake there is reachable from the network.
- **Server-sent events plus POST** (ADR-0009's fallback): only if SP-TAILNET shows WebSockets do not hold through `tailscale serve`; that spike is postponed (plan, SP-TAILNET).

## Consequences

- Need: a WebSocket endpoint for `/api/v1/sync` that refuses large messages before reading them.
- Updates: versions are pinned in the workspace's `Cargo.toml`; Dependabot moves axum, and `tokio-tungstenite` moves with it (the dev-dependency must match axum's version, or the test builds a second copy).
- Failures: a malformed handshake gets axum's rejection; a message over the limit or a frame that does not decode ends the connection, and the device reconnects and catches up from its version vectors.
- Licences: MIT or MIT/Apache-2.0 for every added crate; `cargo deny check` passes without a new exception.
- The app's sync client is not part of this record; it needs its own WebSocket client in `paigares-sync` (the only crate besides `recognize` and the server with network code) and decides then whether `tokio-tungstenite` serves it too.

## Links

- [ADR-0009](0009-sync-protocol.md), [ADR-0018](0018-auth.md)
- Plan "Sync, Server und Zusammenarbeit"; pull request #32 (sync core)
