//! # paigares-model
//!
//! The vocabulary every other part of Paigares shares: ids and hashes, the enums the plan names,
//! the API types (later: the AST and the `Command`/`Query`/`Event` lists), the capabilities a
//! core or server reports, and the error envelope of REST and RPC.
//!
//! - [`id`]: UUIDv7 ids in 26-character Crockford base32, sortable as text; a monotonic
//!   generator; deterministic UUIDv8 ids for things created automatically (a lecture in a learned
//!   slot, a card, the 0.3 import).
//! - [`Hash`](struct@Hash): BLAKE3-256 content hashes for blobs.
//! - [`enums`]: tools and inks (re-exported from `paigares-ink`, which stores them by code),
//!   block types, action frequency, section kinds, paper, marks, roles and server modes.
//! - [`capabilities`]: what a core (device or hub) can do; served by `/api/v1/capabilities`.
//! - [`api`]: the `/api/v1/hello` answer and the error envelope.
//! - [`ops`]: the commands, queries and events of Test 1 (the `api!` list), the contract
//!   between the Svelte UI and the core (`docs/api/test1.md`).
//! - [`import`]: the 0.3 import command and its report.
//! - [`backup`]: backups of a data directory (`paigares backup`, `verify`, `restore`): the
//!   requests, the manifest and the reports.
//! - [`pdf`]: PDF slides: the import, blob reads and the text of PDF pages.
//! - [`search`]: the search query, its hits and the PDF text it indexes.
//! - [`server`]: a device and its home server: checking an address, pairing, the sync status
//!   and the paired devices.
//! - [`hub`]: the home server's account, pairing and device commands (hub role only).
//! - [`reading`]: readings and corrections as they are stored in a page, the region hash, and the
//!   operations of the Reinschrift panel and the reader.
//! - [`ast`]: the typeset document of a section (`typeset.get`): one structure for the preview
//!   and every export.
//! - [`export`]: the export surface: what a section offers, where the file goes, the job.
//! - [`wire`]: the bytes of that contract: the call frame and the ink batch v1.
//!
//! Rust returns error codes and parameters, never UI text; the UI translates `msg_key` with
//! Paraglide. Every type derives serde. With the `ts` feature, ts-rs derives the TypeScript bindings and
//! `cargo xtask codegen` writes them to `packages/api/src/generated/`; `--check` keeps them equal
//! to these types. The crate builds for wasm32.

pub mod api;
pub mod ast;
pub mod backup;
pub mod cancel;
pub mod capabilities;
#[cfg(feature = "ts")]
pub mod codegen;
pub mod enums;
pub mod export;
mod hash;
pub mod hub;
pub mod id;
pub mod image;
pub mod import;
pub mod ops;
pub mod pdf;
pub mod reading;
pub mod search;
pub mod server;
pub mod wire;

pub use api::{ApiError, AuthMethod, ErrorCode, ErrorEnvelope, ErrorParam, ServerHello};
pub use cancel::CancelToken;
pub use capabilities::Capabilities;
pub use enums::{
    Accel, BlockType, CoreRole, ExportFormat, Feature, Frequency, HighlighterId, InkId, InputKind,
    Lang, MarkKind, PaperFormat, PaperPattern, ReadingRoute, RecognitionMode, RegionKind, Role,
    SectionKind, Subject, Tool, TypesetView, WebMode,
};
pub use hash::{Hash, HashParseError};
pub use id::{
    CardId, CorrectionId, DeviceId, DocId, Id, IdGenerator, IdParseError, ItemId, JobId, MarkId,
    ReviewId, SectionId, SessionId, StrokeId, UserId,
};
pub use reading::RegionHash;

/// The sync and RPC protocol version this build speaks.
pub const PROTOCOL: u16 = 1;
