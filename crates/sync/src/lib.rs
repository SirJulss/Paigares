//! # paigares-sync
//!
//! How replicas converge (plan "Sync, Server und Zusammenarbeit", architecture §6):
//! - **Consistency:** AP, causal per document through Loro. Only accounts, tokens, roles and
//!   pairing are strongly consistent, and they live on the server.
//! - **Transport:** one WebSocket per client (`/api/v1/sync` for apps with a device token,
//!   `/api/v1/rpc` for browsers), REST next to it, blobs over HTTPS with Range and resumable
//!   uploads.
//! - **Flow:** `Hello` → `Welcome` (min_client, server time); `Changes` since a cursor; `Join` per
//!   document with its version vector; `Update` frames acknowledged by `Ack`, at most 256 KiB per
//!   frame; `Ping` every 60 s measures the clock offset ([`ClockOffset`]).
//! - **Rebase:** on `Error{rejected}`, `RoleChanged` or `Revoked` the client replaces its replica
//!   with the server state and replays its difference under a new peer; what the role forbids
//!   becomes a private conflict copy.
//!
//! The state machines are sans-IO: transports (`WsTransport` and, for property tests, a
//! `SimTransport` that drops, duplicates and reorders) are injected. Network code lives only in
//! this crate, `recognize` and the server.

mod clock;
mod frame;

pub use clock::ClockOffset;
pub use frame::{Frame, Hello, Welcome};

/// Largest WebSocket frame; larger updates are fragmented.
pub const MAX_FRAME_BYTES: usize = 256 * 1024;

/// The client must send `Hello` within this time after the upgrade.
pub const HELLO_TIMEOUT_MS: u64 = 5_000;

/// Interval of `Ping` frames.
pub const PING_INTERVAL_MS: u64 = 60_000;

/// `DocChanged` frames per page of a `Changes` answer.
pub const CHANGES_PAGE: u32 = 500;

/// Updates per second and connection before the server sends `SlowDown`.
pub const MAX_UPDATES_PER_SECOND: u32 = 50;

/// Burst allowance for updates.
pub const UPDATE_BURST: u32 = 200;

/// Lifetime of presence entries in the ephemeral store.
pub const PRESENCE_TTL_MS: u64 = 30_000;

/// Lifetime of a recognition lease (`Claim`).
pub const LEASE_MS: u64 = 60_000;
