//! What the server checks on every batch before it touches a document (plan "Sync, Server und
//! Zusammenarbeit", Räume). The server calls [`check_batch`]; it applies the batch to a fork
//! and answers the fork, so the real document only ever sees batches that passed.
//!
//! - **Shape** ([`paigares_doc::validate::check_update`]): size, decodable update, no missing
//!   dependencies, kind and a page's course unchanged, schema never lowered, every stroke
//!   decodes, no private containers in shared documents (marks never in pages).
//! - **Limits:** a document's stored size plus the batch stays within the limit of its kind
//!   (page, notebook and private 16 MiB, library 4 MiB); a page holds at most 500 items, each
//!   a plain value (a nested container would hide any number of entries behind one key).
//! - **Peer binding:** `peers[p]` is written only by a change of `p`, and names the signed-in
//!   person. Every peer with changes in the batch must have such an entry, and a peer the
//!   server bound to one person is never accepted from another.
//! - **`ink_author`:** a new stroke carries the person of the batch; a piece of the precision
//!   eraser carries the author of a stroke the same batch removes; an existing entry never
//!   changes, and goes only together with its stroke.

use std::collections::{HashMap, HashSet};

use paigares_doc::loro::{LoroDoc, LoroValue, ValueOrContainer};
use paigares_doc::validate::{Invalid, check_update};
use paigares_doc::value::{as_str, last_editor, map_entries, map_len, parse_id_key};
use paigares_doc::{DocKind, header, key, page, page_notebook};
use paigares_model::{DocId, UserId};

use crate::hub::Author;
use crate::link::MAX_BATCH_BYTES;

/// The root map of a page's items.
pub const ITEMS: &str = "items";

/// The server's limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Largest batch in bytes.
    pub max_batch: usize,
    /// Largest page: its stored size plus the batch.
    pub max_page_bytes: u64,
    /// Largest notebook (a course: sections, page index, tray, cards).
    pub max_notebook_bytes: u64,
    /// Largest library (courses and the photo inbox).
    pub max_library_bytes: u64,
    /// Largest private document (preferences, marks, card state, reviews).
    pub max_private_bytes: u64,
    /// Most items on a page.
    pub max_items: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_batch: MAX_BATCH_BYTES,
            max_page_bytes: 16 * 1024 * 1024,
            max_notebook_bytes: 16 * 1024 * 1024,
            max_library_bytes: 4 * 1024 * 1024,
            max_private_bytes: 16 * 1024 * 1024,
            max_items: 500,
        }
    }
}

impl Limits {
    /// The largest stored size of a document of `kind`.
    pub fn max_bytes(&self, kind: DocKind) -> u64 {
        match kind {
            DocKind::Page => self.max_page_bytes,
            DocKind::Notebook => self.max_notebook_bytes,
            DocKind::Library => self.max_library_bytes,
            DocKind::Private => self.max_private_bytes,
        }
    }
}

/// Why a batch is rejected. The text names keys and peers, never note content.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Rejection {
    /// The batch breaks the document's schema.
    #[error(transparent)]
    Invalid(#[from] Invalid),
    /// The document would grow beyond the limit of its kind.
    #[error("the document would hold {bytes} bytes, more than {max}")]
    TooLarge {
        /// Stored size plus the batch.
        bytes: u64,
        /// The limit.
        max: u64,
    },
    /// The page would hold too many items.
    #[error("the page would hold {n} items, more than {max}")]
    TooManyItems {
        /// Items after the batch.
        n: usize,
        /// The limit.
        max: usize,
    },
    /// An item is a container, not a plain value.
    #[error("items[{0}] is a container")]
    NestedItem(String),
    /// A change comes from a peer bound to another person, or names another person.
    #[error("peer {0} belongs to someone else")]
    ForeignPeer(u64),
    /// A `peers` entry is missing, malformed or written by another peer.
    #[error("peers[{peer}]: {reason}")]
    PeerEntry {
        /// The peer.
        peer: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// An `ink_author` entry breaks its rules.
    #[error("ink_author[{stroke}]: {reason}")]
    Author {
        /// The stroke id.
        stroke: String,
        /// What is wrong.
        reason: &'static str,
    },
}

/// A batch that passed.
#[derive(Debug)]
pub struct Checked {
    /// The document with the batch applied.
    pub fork: LoroDoc,
    /// Its kind.
    pub kind: DocKind,
    /// A page's course.
    pub parent: Option<DocId>,
    /// The peers with changes in the batch; the server binds those it did not know.
    pub peers: Vec<u64>,
    /// Whether the batch brought anything new.
    pub changed: bool,
}

/// The person a `peers` entry names.
fn entry_user(value: &LoroValue) -> Option<UserId> {
    match value {
        LoroValue::Map(m) => m
            .get(key::USER)
            .and_then(as_str)
            .and_then(parse_id_key)
            .map(UserId),
        _ => None,
    }
}

fn check_peers(
    base: &LoroDoc,
    fork: &LoroDoc,
    author: &Author,
    bound: &dyn Fn(u64) -> Option<UserId>,
) -> Result<Vec<u64>, Rejection> {
    let before: HashMap<String, LoroValue> = map_entries(base, key::PEERS).into_iter().collect();
    let after: HashMap<String, LoroValue> = map_entries(fork, key::PEERS).into_iter().collect();
    for k in before.keys() {
        if !after.contains_key(k) {
            return Err(Rejection::PeerEntry {
                peer: k.clone(),
                reason: "an entry was removed",
            });
        }
    }
    for (k, v) in &after {
        if before.get(k) == Some(v) {
            continue;
        }
        let entry = |reason| Rejection::PeerEntry {
            peer: k.clone(),
            reason,
        };
        let peer: u64 = k.parse().map_err(|_| entry("the key is not a peer"))?;
        if last_editor(fork, key::PEERS, k) != Some(peer) {
            return Err(entry("written by another peer"));
        }
        if before.contains_key(k) {
            return Err(entry("an entry changed"));
        }
        if entry_user(v).is_none() {
            return Err(entry("no user"));
        }
    }
    let from = base.oplog_vv();
    let mut peers = Vec::new();
    for (&peer, &counter) in fork.oplog_vv().iter() {
        if from.get(&peer).copied().unwrap_or(0) >= counter {
            continue;
        }
        let user =
            after
                .get(&peer.to_string())
                .and_then(entry_user)
                .ok_or(Rejection::PeerEntry {
                    peer: peer.to_string(),
                    reason: "a peer with changes has no entry",
                })?;
        if user != author.user || bound(peer).is_some_and(|u| u != author.user) {
            return Err(Rejection::ForeignPeer(peer));
        }
        peers.push(peer);
    }
    Ok(peers)
}

fn check_authors(base: &LoroDoc, fork: &LoroDoc, author: &Author) -> Result<(), Rejection> {
    let before: HashMap<String, LoroValue> =
        map_entries(base, page::INK_AUTHOR).into_iter().collect();
    let after: HashMap<String, LoroValue> =
        map_entries(fork, page::INK_AUTHOR).into_iter().collect();
    let ink_before: HashSet<String> = map_entries(base, page::INK)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let ink_after: HashSet<String> = map_entries(fork, page::INK)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    // Authors of strokes this batch removes: their pieces may carry them.
    let removed: HashSet<UserId> = ink_before
        .difference(&ink_after)
        .filter_map(|k| before.get(k).and_then(page::decode_author))
        .collect();
    for (k, v) in &after {
        let wrong = |reason| Rejection::Author {
            stroke: k.clone(),
            reason,
        };
        match before.get(k) {
            Some(old) if old != v => return Err(wrong("an existing entry changed")),
            Some(_) => {}
            None => {
                let user = page::decode_author(v).ok_or(wrong("not a user id"))?;
                if user != author.user && !removed.contains(&user) {
                    return Err(wrong("a new stroke names another person"));
                }
            }
        }
    }
    for k in before.keys() {
        if !after.contains_key(k) && ink_after.contains(k) {
            return Err(Rejection::Author {
                stroke: k.clone(),
                reason: "removed while the stroke stays",
            });
        }
    }
    Ok(())
}

/// Checks `update` from `author` against `base` (`None` for a document the server does not
/// have yet). `bound` answers the person the server bound a peer to; `stored` is the size the
/// document has on the server.
pub fn check_batch(
    base: Option<&LoroDoc>,
    update: &[u8],
    author: &Author,
    bound: &dyn Fn(u64) -> Option<UserId>,
    stored: u64,
    limits: &Limits,
) -> Result<Checked, Rejection> {
    let empty;
    let base = match base {
        Some(b) => b,
        None => {
            empty = LoroDoc::new();
            &empty
        }
    };
    let fork = check_update(base, update, limits.max_batch)?;
    let head = header(&fork).map_err(|e| Invalid::Meta(e.to_string()))?;
    let changed = fork.oplog_vv() != base.oplog_vv();
    let peers = check_peers(base, &fork, author, bound)?;
    let bytes = stored + update.len() as u64;
    let max = limits.max_bytes(head.kind);
    if changed && bytes > max {
        return Err(Rejection::TooLarge { bytes, max });
    }
    let mut parent = None;
    if head.kind == DocKind::Page {
        parent = page_notebook(&fork);
        let mut nested = None;
        fork.get_map(ITEMS).for_each(|k, v| {
            if nested.is_none() && matches!(v, ValueOrContainer::Container(_)) {
                nested = Some(k.to_owned());
            }
        });
        if let Some(k) = nested {
            return Err(Rejection::NestedItem(k));
        }
        let n = map_len(&fork, ITEMS);
        if n > limits.max_items {
            return Err(Rejection::TooManyItems {
                n,
                max: limits.max_items,
            });
        }
        check_authors(base, &fork, author)?;
    }
    Ok(Checked {
        fork,
        kind: head.kind,
        parent,
        peers,
        changed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_doc::loro::ExportMode;
    use paigares_doc::value::{id_key, map_set};
    use paigares_doc::{ensure_peer, new_page_at};
    use paigares_ink::{Colour, InkId, Point, Stroke, Tool};
    use paigares_model::{DeviceId, Id, StrokeId};

    fn user(n: u128) -> UserId {
        UserId(Id::from_u128(n))
    }

    fn me() -> Author {
        Author {
            user: user(1),
            device: DeviceId(Id::from_u128(11)),
        }
    }

    fn stroke() -> LoroValue {
        let mut s = Stroke::new(Tool::Ballpoint, Colour::Ink(InkId::Ink), 160);
        s.points = vec![
            Point::default(),
            Point {
                x: 30,
                y: 9,
                ..Point::default()
            },
        ];
        LoroValue::from(paigares_ink::encode(&s).unwrap())
    }

    fn sid(n: u8) -> String {
        id_key(StrokeId(Id::v7(1_797_400_000_000, [n; 10])).0)
    }

    /// A page of user 1, created and recorded by its own peer.
    fn base() -> LoroDoc {
        let course = DocId(Id::from_u128(3));
        let doc = new_page_at(course, 1, Some(7)).unwrap();
        ensure_peer(&doc, user(1), Id::from_u128(11)).unwrap();
        doc.commit();
        doc
    }

    /// The update a replica with `peer` and `who` makes with `edit`.
    fn batch(base: &LoroDoc, peer: u64, who: UserId, edit: impl FnOnce(&LoroDoc)) -> Vec<u8> {
        let r = base.fork();
        r.set_peer_id(peer).unwrap();
        edit(&r);
        ensure_peer(&r, who, Id::from_u128(12)).unwrap();
        r.commit();
        r.export(ExportMode::updates(&base.oplog_vv())).unwrap()
    }

    fn add(doc: &LoroDoc, n: u8, author: UserId) {
        map_set(doc, page::INK, &sid(n), Some(&stroke())).unwrap();
        map_set(
            doc,
            page::INK_AUTHOR,
            &sid(n),
            Some(&page::encode_author(author)),
        )
        .unwrap();
    }

    fn none(_: u64) -> Option<UserId> {
        None
    }

    fn check(base: &LoroDoc, update: &[u8]) -> Result<Checked, Rejection> {
        check_batch(Some(base), update, &me(), &none, 0, &Limits::default())
    }

    #[test]
    fn a_good_batch_passes_and_names_its_peers() {
        let base = base();
        let update = batch(&base, 21, user(1), |d| add(d, 1, user(1)));
        let checked = check(&base, &update).unwrap();
        assert!(checked.changed);
        assert_eq!(checked.peers, vec![21]);
        assert_eq!(checked.kind, DocKind::Page);
        assert_eq!(checked.parent, Some(DocId(Id::from_u128(3))));
        // The same batch again brings nothing new.
        let after = checked.fork;
        let again = check(&after, &update).unwrap();
        assert!(!again.changed);
        // A whole new document: the first batch has its header.
        let whole = after.export(ExportMode::all_updates()).unwrap();
        let fresh = check_batch(None, &whole, &me(), &none, 0, &Limits::default()).unwrap();
        assert!(fresh.peers.contains(&7) && fresh.peers.contains(&21));
    }

    #[test]
    fn peer_binding() {
        let base = base();
        // A peer that names another person.
        let other = batch(&base, 21, user(2), |d| add(d, 1, user(1)));
        assert_eq!(check(&base, &other).err(), Some(Rejection::ForeignPeer(21)));
        // A peer the server bound to another person.
        let mine = batch(&base, 21, user(1), |d| add(d, 1, user(1)));
        let bound = |p: u64| (p == 21).then_some(user(2));
        assert_eq!(
            check_batch(Some(&base), &mine, &me(), &bound, 0, &Limits::default()).err(),
            Some(Rejection::ForeignPeer(21))
        );
        // A peer that writes another peer's entry.
        let forged = {
            let r = base.fork();
            r.set_peer_id(21).unwrap();
            ensure_peer(&r, user(1), Id::from_u128(12)).unwrap();
            let entry = paigares_doc::loro::LoroValue::from(std::collections::HashMap::from([(
                key::USER.to_owned(),
                LoroValue::from(user(1).to_string()),
            )]));
            map_set(&r, key::PEERS, "99", Some(&entry)).unwrap();
            r.commit();
            r.export(ExportMode::updates(&base.oplog_vv())).unwrap()
        };
        assert!(matches!(
            check(&base, &forged),
            Err(Rejection::PeerEntry {
                reason: "written by another peer",
                ..
            })
        ));
        // Changes without an entry.
        let anonymous = {
            let r = base.fork();
            r.set_peer_id(21).unwrap();
            add(&r, 1, user(1));
            r.commit();
            r.export(ExportMode::updates(&base.oplog_vv())).unwrap()
        };
        assert!(matches!(
            check(&base, &anonymous),
            Err(Rejection::PeerEntry {
                reason: "a peer with changes has no entry",
                ..
            })
        ));
    }

    #[test]
    fn ink_author_rules() {
        let base = base();
        let first = batch(&base, 21, user(1), |d| add(d, 1, user(1)));
        let page = check(&base, &first).unwrap().fork;
        // A new stroke naming someone else.
        let other = batch(&page, 22, user(1), |d| add(d, 2, user(2)));
        assert!(matches!(
            check(&page, &other),
            Err(Rejection::Author {
                reason: "a new stroke names another person",
                ..
            })
        ));
        // An existing entry changed.
        let changed = batch(&page, 22, user(1), |d| {
            map_set(
                d,
                page::INK_AUTHOR,
                &sid(1),
                Some(&page::encode_author(user(2))),
            )
            .unwrap();
        });
        assert!(matches!(
            check(&page, &changed),
            Err(Rejection::Author {
                reason: "an existing entry changed",
                ..
            })
        ));
        // An entry removed while its stroke stays.
        let orphaned = batch(&page, 22, user(1), |d| {
            map_set(d, page::INK_AUTHOR, &sid(1), None).unwrap();
        });
        assert!(check(&page, &orphaned).is_err());
        // Erasing with the eraser: the stroke goes with its author.
        let erased = batch(&page, 22, user(1), |d| {
            map_set(d, page::INK, &sid(1), None).unwrap();
            map_set(d, page::INK_AUTHOR, &sid(1), None).unwrap();
        });
        assert!(check(&page, &erased).is_ok());
    }

    #[test]
    fn pieces_inherit_the_author_of_the_stroke_they_replace() {
        // A stroke of user 2 (written on a shared page), erased in part by user 1: the pieces
        // carry user 2, and only because the same batch removes user 2's stroke.
        let base = base();
        let theirs = {
            let r = base.fork();
            r.set_peer_id(30).unwrap();
            add(&r, 1, user(2));
            ensure_peer(&r, user(2), Id::from_u128(20)).unwrap();
            r.commit();
            r.export(ExportMode::updates(&base.oplog_vv())).unwrap()
        };
        let page = base.fork();
        page.import(&theirs).unwrap();
        let pieces = batch(&page, 22, user(1), |d| {
            map_set(d, page::INK, &sid(1), None).unwrap();
            map_set(d, page::INK_AUTHOR, &sid(1), None).unwrap();
            add(d, 2, user(2));
            add(d, 3, user(2));
        });
        assert!(check(&page, &pieces).is_ok());
        let without = batch(&page, 22, user(1), |d| add(d, 2, user(2)));
        assert!(check(&page, &without).is_err());
    }

    #[test]
    fn every_kind_has_a_size_limit() {
        for (kind, doc) in [
            (
                DocKind::Library,
                paigares_doc::library::new_library(user(1), 0).unwrap(),
            ),
            (
                DocKind::Private,
                paigares_doc::private::new_private(user(1), 0).unwrap(),
            ),
        ] {
            ensure_peer(&doc, user(1), Id::from_u128(11)).unwrap();
            doc.commit();
            let update = batch(&doc, 21, user(1), |d| {
                map_set(d, "zz_new", "x", Some(&LoroValue::from(vec![7u8; 2048]))).unwrap();
            });
            let tight = Limits {
                max_library_bytes: 1024,
                max_private_bytes: 1024,
                ..Limits::default()
            };
            let r = check_batch(Some(&doc), &update, &me(), &none, 0, &tight);
            assert!(
                matches!(r, Err(Rejection::TooLarge { .. })),
                "{kind:?}: {r:?}"
            );
            assert!(check_batch(Some(&doc), &update, &me(), &none, 0, &Limits::default()).is_ok());
        }
        assert_eq!(
            Limits::default().max_bytes(DocKind::Library),
            4 * 1024 * 1024
        );
        assert_eq!(
            Limits::default().max_bytes(DocKind::Notebook),
            16 * 1024 * 1024
        );
    }

    #[test]
    fn limits_of_a_page() {
        let base = base();
        let big = batch(&base, 21, user(1), |d| add(d, 1, user(1)));
        let small = Limits {
            max_page_bytes: 10,
            ..Limits::default()
        };
        assert!(matches!(
            check_batch(Some(&base), &big, &me(), &none, 0, &small),
            Err(Rejection::TooLarge { .. })
        ));
        let items = batch(&base, 21, user(1), |d| {
            for i in 0..3 {
                map_set(d, ITEMS, &format!("item{i}"), Some(&LoroValue::from(1i64))).unwrap();
            }
        });
        let few = Limits {
            max_items: 2,
            ..Limits::default()
        };
        assert!(matches!(
            check_batch(Some(&base), &items, &me(), &none, 0, &few),
            Err(Rejection::TooManyItems { n: 3, max: 2 })
        ));
        // A nested container behind one item key: hundreds of entries inside count as one.
        let nested = batch(&base, 21, user(1), |d| {
            let inner = d
                .get_map(ITEMS)
                .insert_container("box", paigares_doc::loro::LoroMap::new())
                .unwrap();
            for i in 0..600 {
                inner.insert(&format!("k{i}"), 1i64).unwrap();
            }
        });
        assert_eq!(
            check(&base, &nested).err(),
            Some(Rejection::NestedItem("box".into()))
        );
        // Marks never enter a page.
        let marks = batch(&base, 21, user(1), |d| {
            map_set(d, "marks", "m", Some(&LoroValue::from(true))).unwrap();
        });
        assert!(matches!(check(&base, &marks), Err(Rejection::Invalid(_))));
    }
}
