//! Frames on the sync WebSocket (architecture §6.2). The wire encoding (CBOR) and fragmentation
//! come with the state machines in M2; the frame set is fixed here.

use paigares_model::{DeviceId, DocId, ErrorCode, ReadingRoute, Role, UserId};
use serde::{Deserialize, Serialize};

/// The first frame of a client, within 5 s of the upgrade.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Protocol version, see [`paigares_model::PROTOCOL`].
    pub protocol: u16,
    /// App version (semver).
    pub app: String,
    /// `linux`, `windows`, `macos`, `android` or `web`.
    pub platform: String,
    /// The Loro peer of the client's main replicas for this process.
    pub main_peer: u64,
    /// Where this session's handwriting is read; the server reads for `server` sessions.
    pub routing: ReadingRoute,
    /// Digest of the client's capabilities, so the server can skip unchanged ones.
    pub caps_digest: u64,
}

/// The server's answer to [`Hello`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
    /// Protocol version.
    pub protocol: u16,
    /// Server version (semver).
    pub server: String,
    /// Oldest app version the server accepts.
    pub min_client: String,
    /// The signed-in person.
    pub user: UserId,
    /// The paired device; browsers get a session id here.
    pub device: DeviceId,
    /// The server's change counter now.
    pub hub_seq: u64,
    /// Server time in ms since the Unix epoch.
    pub now_ms: u64,
}

/// A frame on the sync connection. Client and server use the same set; each variant documents
/// who sends it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Frame {
    /// Client: opens the session.
    Hello(Hello),
    /// Server: accepts the session.
    Welcome(Welcome),
    /// Client: list documents that changed after `since`.
    Changes {
        /// Cursor (`hub_seq`).
        since: u64,
    },
    /// Server: a readable document changed (paged answer to `Changes`, and live afterwards).
    DocChanged {
        /// The document.
        doc: DocId,
        /// The change counter after the change.
        hub_seq: u64,
    },
    /// Server: the end of a `Changes` page.
    ChangesDone {
        /// Cursor for the next request.
        hub_seq: u64,
    },
    /// Client: join a document's room (needs read access).
    Join {
        /// The document.
        doc: DocId,
        /// Encoded Loro version vector of the client.
        vv: Vec<u8>,
    },
    /// Server: joined, with the role and what the client lacks.
    Joined {
        /// The document.
        doc: DocId,
        /// The client's role in its course.
        role: Role,
        /// Loro updates since the client's version vector.
        updates: Vec<u8>,
    },
    /// Server: send what I lack.
    Want {
        /// The document.
        doc: DocId,
        /// Encoded Loro version vector of the server.
        vv: Vec<u8>,
    },
    /// Either side: Loro updates (needs write access).
    Update {
        /// The document.
        doc: DocId,
        /// Sender-chosen batch id, echoed by `Ack`.
        batch: u64,
        /// Loro update bytes.
        bytes: Vec<u8>,
    },
    /// Either side: the batch is stored.
    Ack {
        /// The document.
        doc: DocId,
        /// The batch id.
        batch: u64,
    },
    /// Either side: presence (Loro ephemeral store, TTL 30 s, never persisted).
    Ephemeral {
        /// The document.
        doc: DocId,
        /// Encoded ephemeral state.
        bytes: Vec<u8>,
    },
    /// Either side: a recognition lease for 60 s, so no region is read twice.
    Claim {
        /// Region input hash (hex).
        region: String,
        /// Model id.
        model: String,
    },
    /// Client: clock probe.
    Ping {
        /// Client time at sending, ms.
        t0: u64,
    },
    /// Server: clock answer.
    Pong {
        /// The client time from `Ping`.
        t0: u64,
        /// Server time, ms.
        ts: u64,
    },
    /// Server: too many updates; wait before sending more.
    SlowDown {
        /// Wait time in ms.
        retry_after_ms: u32,
    },
    /// Server: the client's role in a course changed; the client rebases.
    RoleChanged {
        /// A document of the course.
        doc: DocId,
        /// The new role, or `None` when access was removed.
        role: Option<Role>,
    },
    /// Server: this device was removed; local data stays.
    Revoked,
    /// Server: a request failed.
    Error {
        /// The document, if the error concerns one.
        doc: Option<DocId>,
        /// What went wrong (`rejected` makes the client rebase).
        code: ErrorCode,
        /// Diagnostic detail for logs, never shown as UI text.
        reason: Option<String>,
    },
}

impl Frame {
    /// The frame's name, as in logs and metrics.
    pub const fn name(&self) -> &'static str {
        match self {
            Frame::Hello(_) => "hello",
            Frame::Welcome(_) => "welcome",
            Frame::Changes { .. } => "changes",
            Frame::DocChanged { .. } => "doc_changed",
            Frame::ChangesDone { .. } => "changes_done",
            Frame::Join { .. } => "join",
            Frame::Joined { .. } => "joined",
            Frame::Want { .. } => "want",
            Frame::Update { .. } => "update",
            Frame::Ack { .. } => "ack",
            Frame::Ephemeral { .. } => "ephemeral",
            Frame::Claim { .. } => "claim",
            Frame::Ping { .. } => "ping",
            Frame::Pong { .. } => "pong",
            Frame::SlowDown { .. } => "slow_down",
            Frame::RoleChanged { .. } => "role_changed",
            Frame::Revoked => "revoked",
            Frame::Error { .. } => "error",
        }
    }

    /// Whether the frame changes a document and so needs write access.
    pub const fn needs_write(&self) -> bool {
        matches!(self, Frame::Update { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_model::Id;

    #[test]
    fn frames_are_tagged_by_name() {
        let doc = DocId(Id::v7(1_797_400_000_000, [1; 10]));
        let frames = [
            Frame::Changes { since: 7 },
            Frame::Update {
                doc,
                batch: 3,
                bytes: vec![1, 2, 3],
            },
            Frame::RoleChanged {
                doc,
                role: Some(Role::Viewer),
            },
            Frame::Revoked,
            Frame::Error {
                doc: None,
                code: ErrorCode::Rejected,
                reason: Some("ink value does not decode".into()),
            },
        ];
        for frame in frames {
            let json = serde_json::to_value(&frame).unwrap();
            assert_eq!(json["t"], frame.name());
            let back: Frame = serde_json::from_value(json).unwrap();
            assert_eq!(back, frame);
        }
        assert!(
            Frame::Update {
                doc,
                batch: 1,
                bytes: vec![]
            }
            .needs_write()
        );
        assert!(!Frame::Join { doc, vv: vec![] }.needs_write());
    }
}
