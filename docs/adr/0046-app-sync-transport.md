# ADR-0046: The app's sync transport: `tokio-tungstenite`, `hyper` and `rustls` with a pinned certificate

**Status:** Accepted

**Date:** 2026-12-20

**Deciders:** SirJulss and the build

## Context

ADR-0043 gave the home server its WebSocket and left the app's client open: "it needs its own WebSocket client in `paigares-sync` and decides then whether `tokio-tungstenite` serves it too". Test 2 needs that client now. A device has to:

- ask a home server who it is (`GET /api/v1/hello`), pair (`POST /api/v1/pair`), ask for a code to show and list and remove devices, all small JSON requests;
- hold one WebSocket to `/api/v1/sync` with its device token and reconnect when it drops;
- obey the owner's rule of 19 December 2026 (plan, "Loopback ohne TLS"): plain `http://` and `ws://` only to an address that resolves to loopback, or a Unix socket; everything else needs TLS. The home server's own TLS listener (`tls_listen`, WireGuard) has a self-signed certificate whose SHA-256 fingerprint the pairing link carries, and the apps pin it (plan, "Sync, Server und Zusammenarbeit").

The rule is about the resolved address, so the client must connect to exactly the address it checked. A client that takes a URL and resolves it again by itself cannot promise that.

## Decision

`paigares-sync` gets a feature `transport` (on for native builds of the core, off for wasm32) with these libraries:

- **`tokio`** (current-thread runtime on the connection's own thread; `net`, `time`, `sync`, `io-util`): already in the tree for the server.
- **`tokio-tungstenite` 0.29** with `futures-util` for the WebSocket: the crate axum's `ws` feature uses on the server, so both ends share one implementation and no crate is added. The client hands it a stream it opened itself (`client_async_with_config`), with messages capped at 256 KiB like the server.
- **`hyper` 1 (`client`, `http1`), `hyper-util` (`tokio`) and `http-body-util`** for the HTTP requests: all three are in the tree through axum; only features are turned on. Each request runs on a connection of its own on a stream we opened; answers above 1 MiB are cut off.
- **`rustls` 0.23 and `tokio-rustls` 0.26 with the `ring` provider**, TLS 1.3 only, for the pinned connection. New crates: `rustls`, `rustls-pki-types`, `rustls-webpki`, `ring`, `untrusted`, `subtle`, `zeroize`, `tokio-rustls` (and `windows-sys` 0.52 for `ring` on Windows).
- **`sha2`** (already in the tree) for the certificate fingerprint.

`Target::resolve` resolves a name once, checks the rule on the resolved addresses (all of them must be loopback for plain HTTP) and keeps them; every connection made from that target goes to one of them, tried in the resolver's order. The sync connection resolves and checks again before each reconnect. TLS accepts exactly the certificate whose SHA-256 fingerprint is pinned and checks the handshake signature with it; name and validity dates are not checked, because nobody vouches for a self-signed certificate. There is no root store: neither `webpki-roots` nor `rustls-platform-verifier` is used, and `https://` without a fingerprint is refused before any connection.

## Options considered

- **This set** (chosen): the WebSocket and HTTP code is what the server already runs; only TLS brings new crates, and it brings no certificate store.
- **`reqwest` for the requests:** it is in the tree through Tauri, but it resolves names itself and connects wherever the second lookup points; pinning the address and the certificate needs its lower layers anyway.
- **Blocking `tungstenite` with read timeouts and our own HTTP/1.1:** no runtime, but a polling loop that wakes several times a second on an idle laptop, and hand-written HTTP parsing that is reachable from the network.
- **`native-tls` or the platform's TLS:** another TLS stack per platform (OpenSSL on Linux and Android), and pinning a self-signed certificate works differently on each.
- **`aws-lc-rs` instead of `ring`:** rustls prefers it since 0.23.48 and marks the `ring` provider deprecated because `ring` has no post-quantum key exchange. `aws-lc-sys` carries the OpenSSL licence next to ISC and Apache-2.0, which is not on the licence list (CLAUDE.md §6) and needs the owner's decision. Until then the client uses `ring` and silences the deprecation at that one line. The TLS path only ever runs inside a WireGuard tunnel.
- **No TLS until the server has a TLS listener:** then the rule "anything but loopback needs TLS" would be a refusal with nothing behind it, and the first network release would add an untested path to code that carries the device token.

## Consequences

- Need: a client that connects only to an address it checked, with one certificate it pinned, for the requests and the WebSocket alike.
- Updates: versions are pinned in the workspace's `Cargo.toml`. `tokio-tungstenite` moves with axum (ADR-0043). A rustls release that removes the `ring` provider forces the `aws-lc-rs` decision above; the deprecation is the reminder.
- Failures: a name that does not resolve, a refused connection or a timeout is "offline", and the connection tries again with a growing wait. A certificate that is not the pinned one never connects and is never overridden; the way out is a new pairing link. A `401` on the upgrade, or a `Revoked` frame, ends the connection for good and the device has to pair again, but only when `hello` at the address still names the server installation the device paired with; otherwise it stays offline with its token.
- Compatibility: Linux, Windows, macOS and Android build `ring` with the C compiler the app build already needs. wasm32 does not build the feature; a browser brings its own sockets.
- Licences: MIT or Apache-2.0 for all, ISC for `ring`, `untrusted` and `rustls-webpki`, BSD-3-Clause for `subtle`; `cargo deny check` passes without a new exception.
- Tests: `crates/sync/tests/transport.rs` runs the client against its own small servers, with two self-signed test certificates in `tests/fixtures/` (the pinned one connects, the other is refused before a byte of the request is sent); `crates/server/tests/app_sync.rs` runs two whole devices against the real server.

## Action items

- Done: the owner decided on 20 December 2026 to stay on `ring` (#62): its licences are on the list, it builds more simply on every platform, and inside WireGuard the post-quantum key exchange of `aws-lc-rs` adds little. A rustls release that removes the `ring` provider reopens the question.
- With the server's TLS listener: the server creates its certificate, `hello` and the pairing link carry the fingerprint, and the end-to-end test runs once over TLS.

## Links

- [ADR-0009](0009-sync-protocol.md), [ADR-0017](0017-no-local-http.md), [ADR-0018](0018-auth.md), [ADR-0043](0043-websocket-through-axum.md)
- Plan "Sync, Server und Zusammenarbeit"; "Entscheidungen beim Bau": "Loopback ohne TLS" (19.12.2026) and the lines of 20.12.2026 on the app's sync
- `docs/screens/pair.md`, acceptance criterion 7
