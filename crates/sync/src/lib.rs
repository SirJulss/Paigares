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
//! The state machines are sans-IO: [`Client`] (a device) and [`Hub`] (the server, all
//! connections) take frames and the time and answer frames; the embedder owns sockets and
//! timers. They reach documents only through [`Replicas`] and [`HubStore`], which the core
//! implements. [`validate::check_batch`] is what the server runs on every batch. Network code
//! lives only in this crate, `recognize` and the server.
//!
//! Reliability rests on the transport in one place only: a link per document knows a lower
//! bound of what the other side holds and sends the difference again until it is acknowledged
//! ([`link`]), so dropped, duplicated and reordered frames, restarts on either side and a
//! server restored from an older backup all end in the same state (property tests in
//! `paigares-testkit`). The one place is a device that deletes its copy of a document: what it
//! sent about the document before must not arrive behind what it sends after, which is the
//! order of a connection ([`link`], "Order").

mod clock;
mod frame;

pub mod blob;
pub mod client;
pub mod hub;
pub mod link;
pub mod semver;
#[cfg(feature = "transport")]
pub mod transport;
pub mod validate;
pub mod wire;

pub use client::{Client, ClientConfig, Cursor, Imported, Phase, Replicas};
pub use clock::ClockOffset;
pub use frame::{Frame, Hello, Welcome};
pub use hub::{Author, ConnId, Hub, HubConfig, HubStore, Out};
pub use link::{MAX_BATCH_BYTES, MAX_PART_BYTES, Source};
pub use paigares_doc::loro::VersionVector;
pub use wire::WireError;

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
