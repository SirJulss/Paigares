//! One document between two endpoints, the same on both sides of a connection.
//!
//! A [`Link`] knows a lower bound of what the other side holds (`peer`, a Loro version vector).
//! What this side has beyond it is pending; there is no queue that could drift (architecture
//! §6.7). One batch is in flight at a time: when its `Ack` comes, the bound rises to the
//! version the batch was exported at, and the next batch carries whatever came since. A batch
//! that is not acknowledged within [`RESEND_MS`] is sent again from the bound, so a lost frame,
//! a lost `Ack` or a lost `Want` only costs time. Duplicates are harmless because a Loro import
//! is idempotent; reordered frames are harmless because an update whose dependencies are
//! missing is not imported, and the receiver answers `Want` with its version instead.

use std::collections::BTreeMap;

use paigares_doc::loro::{LoroDoc, VersionVector};
use paigares_model::DocId;

use crate::Frame;

/// A batch without `Ack` after this long is sent again.
pub const RESEND_MS: u64 = 10_000;

/// Largest update batch in bytes, all parts together: the size limit of a page (plan: ≤ 16 MiB
/// per page). A larger batch is never sent; its document is marked blocked.
pub const MAX_BATCH_BYTES: usize = 16 * 1024 * 1024;

/// Bytes of update in one `Update` frame, so the frame stays within
/// [`MAX_FRAME_BYTES`](crate::MAX_FRAME_BYTES) with its header.
pub const MAX_PART_BYTES: usize = crate::MAX_FRAME_BYTES - 64;

/// Most parts of one batch.
pub const MAX_PARTS: u32 = MAX_BATCH_BYTES.div_ceil(MAX_PART_BYTES) as u32;

/// Batches being reassembled at once per connection; a further one drops the oldest.
const MAX_PARTIAL: usize = 8;

/// Whether `a` holds a change that `b` lacks.
pub fn ahead(a: &VersionVector, b: &VersionVector) -> bool {
    a.iter()
        .any(|(peer, counter)| b.get(peer).copied().unwrap_or(0) < *counter)
}

/// Decodes a version vector from a frame; empty bytes are the empty version.
pub fn decode_vv(bytes: &[u8]) -> Option<VersionVector> {
    if bytes.is_empty() {
        return Some(VersionVector::default());
    }
    VersionVector::decode(bytes).ok()
}

/// Encodes a version vector for a frame; the empty version is empty bytes.
pub fn encode_vv(vv: &VersionVector) -> Vec<u8> {
    if vv.is_empty() {
        Vec::new()
    } else {
        vv.encode()
    }
}

/// The version an update reaches for the peers it contains: whoever sent it holds at least
/// this much.
pub fn update_end(bytes: &[u8]) -> Option<VersionVector> {
    LoroDoc::decode_import_blob_meta(bytes, false)
        .ok()
        .map(|m| m.partial_end_vv)
}

/// A batch on its way.
#[derive(Clone, Debug)]
pub struct Flight {
    /// Its id.
    pub batch: u64,
    /// The sender's version when it was exported.
    pub vv: VersionVector,
    /// When it was sent.
    pub at: u64,
}

/// One document on one connection.
#[derive(Clone, Debug, Default)]
pub struct Link {
    /// The join handshake is done: both sides know each other's version.
    pub joined: bool,
    /// What the other side holds at least.
    pub peer: Option<VersionVector>,
    /// The batch waiting for its `Ack`.
    pub flight: Option<Flight>,
    /// Why this document does not sync on this connection, if it does not.
    pub blocked: Option<String>,
    /// Client: when `Join` was sent and `Joined` has not come yet.
    pub asked_at: Option<u64>,
}

/// What a link needs of the documents.
pub trait Source {
    /// The current version of a document, `None` when it is not here.
    fn version(&mut self, doc: DocId) -> Option<VersionVector>;
    /// The changes of `doc` that the holder of `since` lacks.
    fn export(&mut self, doc: DocId, since: &VersionVector) -> Result<Vec<u8>, String>;
}

impl Link {
    /// Raises the bound after the other side showed it holds `vv`.
    pub fn learn(&mut self, vv: &VersionVector) {
        match &mut self.peer {
            Some(peer) => peer.merge(vv),
            None => self.peer = Some(vv.clone()),
        }
    }

    /// The `Ack` of `batch` came: the other side holds what the batch was exported from.
    pub fn acked(&mut self, batch: u64) -> bool {
        match self.flight.take() {
            Some(f) if f.batch == batch => {
                self.learn(&f.vv);
                true
            }
            other => {
                self.flight = other;
                false
            }
        }
    }

    /// Whether this side has something to send.
    pub fn pending(&self, local: Option<&VersionVector>) -> bool {
        match (&self.peer, local) {
            (Some(peer), Some(local)) => ahead(local, peer),
            _ => false,
        }
    }

    /// Sends what the other side lacks, if the link is ready: joined, not blocked, nothing in
    /// flight. `next_batch` hands out batch ids.
    pub fn flush(
        &mut self,
        doc: DocId,
        src: &mut dyn Source,
        next_batch: &mut u64,
        now: u64,
    ) -> Vec<Frame> {
        if !self.joined || self.blocked.is_some() || self.flight.is_some() {
            return Vec::new();
        }
        let Some(peer) = self.peer.clone() else {
            return Vec::new();
        };
        let Some(local) = src.version(doc) else {
            return Vec::new();
        };
        if !ahead(&local, &peer) {
            return Vec::new();
        }
        let bytes = match src.export(doc, &peer) {
            Ok(b) => b,
            Err(e) => {
                self.blocked = Some(format!("export failed: {e}"));
                return Vec::new();
            }
        };
        if bytes.len() > MAX_BATCH_BYTES {
            self.blocked = Some(format!(
                "a batch of {} bytes is larger than {MAX_BATCH_BYTES}",
                bytes.len()
            ));
            return Vec::new();
        }
        *next_batch += 1;
        let batch = *next_batch;
        self.flight = Some(Flight {
            batch,
            vv: local,
            at: now,
        });
        split(doc, batch, &bytes)
    }

    /// Forgets a batch that waited too long, so the next flush sends again from the bound.
    pub fn expire(&mut self, now: u64) -> bool {
        if self
            .flight
            .as_ref()
            .is_some_and(|f| now.saturating_sub(f.at) >= RESEND_MS)
        {
            self.flight = None;
            return true;
        }
        false
    }
}

/// The `Update` frames of one batch.
pub fn split(doc: DocId, batch: u64, bytes: &[u8]) -> Vec<Frame> {
    let chunks: Vec<&[u8]> = if bytes.is_empty() {
        vec![bytes]
    } else {
        bytes.chunks(MAX_PART_BYTES).collect()
    };
    let parts = chunks.len() as u32;
    chunks
        .into_iter()
        .enumerate()
        .map(|(part, chunk)| Frame::Update {
            doc,
            batch,
            part: part as u32,
            parts,
            bytes: chunk.to_vec(),
        })
        .collect()
}

#[derive(Debug)]
struct Partial {
    parts: Vec<Option<Vec<u8>>>,
    size: usize,
    at: u64,
}

/// Joins the parts of batches; bounded in count and size.
#[derive(Debug, Default)]
pub struct Inbox {
    partial: BTreeMap<(DocId, u64), Partial>,
}

/// A part that cannot belong to any batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadPart;

impl Inbox {
    /// Takes one part; answers the whole batch once its last part is in.
    pub fn accept(
        &mut self,
        doc: DocId,
        batch: u64,
        part: u32,
        parts: u32,
        bytes: Vec<u8>,
        now: u64,
    ) -> Result<Option<Vec<u8>>, BadPart> {
        if parts == 0 || part >= parts || parts > MAX_PARTS || bytes.len() > MAX_PART_BYTES {
            return Err(BadPart);
        }
        if parts == 1 {
            return Ok(Some(bytes));
        }
        let key = (doc, batch);
        if !self.partial.contains_key(&key) && self.partial.len() >= MAX_PARTIAL {
            let oldest = self
                .partial
                .iter()
                .min_by_key(|(_, p)| p.at)
                .map(|(k, _)| *k);
            if let Some(k) = oldest {
                self.partial.remove(&k);
            }
        }
        let entry = self.partial.entry(key).or_insert_with(|| Partial {
            parts: vec![None; parts as usize],
            size: 0,
            at: now,
        });
        if entry.parts.len() != parts as usize {
            self.partial.remove(&key);
            return Err(BadPart);
        }
        let slot = &mut entry.parts[part as usize];
        if slot.is_none() {
            entry.size += bytes.len();
            *slot = Some(bytes);
        }
        if entry.size > MAX_BATCH_BYTES {
            self.partial.remove(&key);
            return Err(BadPart);
        }
        if entry.parts.iter().all(Option::is_some) {
            let whole = self
                .partial
                .remove(&key)
                .map(|p| p.parts.into_iter().flatten().flatten().collect());
            return Ok(whole);
        }
        Ok(None)
    }

    /// Drops batches whose parts stopped coming.
    pub fn expire(&mut self, now: u64) {
        self.partial
            .retain(|_, p| now.saturating_sub(p.at) < RESEND_MS * 3);
    }

    /// Batches being joined.
    pub fn len(&self) -> usize {
        self.partial.len()
    }

    /// No batch is being joined.
    pub fn is_empty(&self) -> bool {
        self.partial.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_model::Id;

    fn doc() -> DocId {
        DocId(Id::from_u128(9))
    }

    #[test]
    fn version_vectors() {
        let a = LoroDoc::new();
        a.get_map("m").insert("k", 1).unwrap();
        a.commit();
        let b = a.fork();
        b.get_map("m").insert("j", 2).unwrap();
        b.commit();
        let (va, vb) = (a.oplog_vv(), b.oplog_vv());
        assert!(ahead(&vb, &va));
        assert!(!ahead(&va, &vb));
        assert!(!ahead(&va, &va));
        assert_eq!(decode_vv(&encode_vv(&vb)), Some(vb.clone()));
        assert_eq!(decode_vv(&[]), Some(VersionVector::default()));
        assert_eq!(encode_vv(&VersionVector::default()), Vec::<u8>::new());
        let update = b
            .export(paigares_doc::loro::ExportMode::updates(&va))
            .unwrap();
        let end = update_end(&update).unwrap();
        assert!(!ahead(&end, &vb));
        let mut known = va.clone();
        known.merge(&end);
        assert!(
            !ahead(&vb, &known),
            "after the update the sender's version is known"
        );
    }

    #[test]
    fn batches_split_and_join_in_any_order() {
        let bytes: Vec<u8> = (0..(MAX_PART_BYTES * 2 + 17)).map(|i| i as u8).collect();
        let frames = split(doc(), 4, &bytes);
        assert_eq!(frames.len(), 3);
        for f in &frames {
            assert!(f.encode().len() <= crate::MAX_FRAME_BYTES);
        }
        let mut inbox = Inbox::default();
        let mut whole = Vec::new();
        // Reversed, then all of them again as duplicates: the batch completes twice, which is
        // harmless (the import is idempotent).
        for f in frames.iter().rev().chain(frames.iter()) {
            let Frame::Update {
                doc,
                batch,
                part,
                parts,
                bytes,
            } = f.clone()
            else {
                unreachable!()
            };
            if let Some(w) = inbox.accept(doc, batch, part, parts, bytes, 0).unwrap() {
                whole.push(w);
            }
        }
        assert_eq!(whole, vec![bytes.clone(), bytes]);
        assert!(inbox.is_empty());
        inbox.accept(doc(), 9, 0, 2, vec![1], 0).unwrap();
        inbox.expire(RESEND_MS * 3);
        assert!(
            inbox.is_empty(),
            "a batch whose parts stopped coming expires"
        );
        assert_eq!(split(doc(), 1, &[]).len(), 1);
    }

    #[test]
    fn bad_parts_and_bounds() {
        let mut inbox = Inbox::default();
        assert_eq!(inbox.accept(doc(), 1, 1, 1, vec![], 0), Err(BadPart));
        assert_eq!(
            inbox.accept(doc(), 1, 0, MAX_PARTS + 1, vec![], 0),
            Err(BadPart)
        );
        assert_eq!(inbox.accept(doc(), 1, 0, 3, vec![1], 0), Ok(None));
        assert_eq!(
            inbox.accept(doc(), 1, 1, 4, vec![1], 0),
            Err(BadPart),
            "another count"
        );
        for batch in 0..20 {
            inbox
                .accept(doc(), 100 + batch, 0, 2, vec![1], batch)
                .unwrap();
        }
        assert_eq!(inbox.len(), MAX_PARTIAL);
    }

    struct One(LoroDoc);

    impl Source for One {
        fn version(&mut self, _: DocId) -> Option<VersionVector> {
            Some(self.0.oplog_vv())
        }
        fn export(&mut self, _: DocId, since: &VersionVector) -> Result<Vec<u8>, String> {
            self.0
                .export(paigares_doc::loro::ExportMode::updates(since))
                .map_err(|e| e.to_string())
        }
    }

    #[test]
    fn one_batch_in_flight_and_resend_after_timeout() {
        let src = LoroDoc::new();
        src.get_map("m").insert("k", 1).unwrap();
        src.commit();
        let mut src = One(src);
        let mut link = Link::default();
        let mut next = 0;
        assert!(
            link.flush(doc(), &mut src, &mut next, 0).is_empty(),
            "not joined"
        );
        link.joined = true;
        link.peer = Some(VersionVector::default());
        assert_eq!(link.flush(doc(), &mut src, &mut next, 0).len(), 1);
        assert!(
            link.flush(doc(), &mut src, &mut next, 1).is_empty(),
            "in flight"
        );
        assert!(!link.expire(RESEND_MS - 1));
        assert!(link.expire(RESEND_MS));
        assert_eq!(link.flush(doc(), &mut src, &mut next, RESEND_MS).len(), 1);
        assert!(!link.acked(1), "the first batch is gone");
        assert!(link.acked(2));
        assert!(
            link.flush(doc(), &mut src, &mut next, RESEND_MS).is_empty(),
            "all sent"
        );
        assert!(!link.pending(src.version(doc()).as_ref()));
    }
}
