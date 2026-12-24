//! The engine's side of sync on a device: versions, exports and imports of main replicas, the
//! documents changed since the sync client last asked, and adopting an account at pairing.
//!
//! An import is checked on a fork with the same validators as a load ([`check_update`]); only
//! then does it reach the main replica. It is saved like a command (one group, durable before
//! the answer), and announced with events without a session, so every window refreshes. Session
//! replicas catch up from the main replica before their next write, and undo leaves keys whose
//! last writer is now another device (ADR-0038, rule 2).

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};

use paigares_doc::loro::{ExportMode, LoroDoc, LoroValue, VersionVector};
use paigares_doc::validate::{Invalid, check_update};
use paigares_doc::value::{
    as_str, from_value, id_key, map_entries, map_get, map_set, parse_id_key, root_maps,
};
use paigares_doc::{
    DocKind, ensure_peer, header, key, library, new_doc, notebook, page, page_notebook, private,
};
use paigares_model::ops::Event;
use paigares_model::{ApiError, DocId};

use paigares_sync::link::{decode_vv, encode_vv};

use super::{Engine, IDENTITY_KEY, Identity, Loaded, internal, storage};
use crate::backing::{DocMeta, Write};
use crate::journal::{ALONE, Change, Journal, Slot};
use crate::sync::{Account, Imported};

/// The root maps of a document kind, `meta` first.
fn maps(kind: DocKind) -> impl Iterator<Item = &'static str> {
    std::iter::once(key::META).chain(kind.containers().iter().copied())
}

/// The root maps of `doc` that hold its content: all but `meta` and `peers`.
fn content_maps(doc: &LoroDoc) -> impl Iterator<Item = String> {
    let maps = root_maps(doc).into_iter();
    maps.filter(|m| m != key::META && m != key::PEERS)
}

type Entries = HashMap<(&'static str, String), LoroValue>;

fn entries(doc: &LoroDoc, kind: DocKind) -> Entries {
    let mut out = HashMap::new();
    for map in maps(kind) {
        for (k, v) in map_entries(doc, map) {
            out.insert((map, k), v);
        }
    }
    out
}

/// The keys an import changed, as journal changes (for the events).
fn diff(doc: DocId, before: &Entries, after: &Entries) -> Vec<Change> {
    let mut changes = Vec::new();
    let keys: BTreeSet<&(&'static str, String)> = before.keys().chain(after.keys()).collect();
    for k in keys {
        let (b, a) = (before.get(k), after.get(k));
        if b != a {
            changes.push(Change {
                slot: Slot {
                    doc,
                    map: k.0,
                    key: k.1.clone(),
                },
                before: b.cloned(),
                after: a.cloned(),
                unit: ALONE,
            });
        }
    }
    changes
}

/// What the device's link to its home server needs of the engine (`crate::server`).
#[cfg(feature = "native")]
impl Engine {
    /// A value of the device's own key-value store; `None` when it was never written.
    pub(crate) fn kv_get(&mut self, key: &str) -> Result<Option<Vec<u8>>, ApiError> {
        self.backing.kv_get(key).map_err(storage)
    }

    /// Writes a value of the device's own key-value store with the group being built.
    pub(crate) fn kv_put(&mut self, key: &str, value: Vec<u8>) {
        self.batch.writes.push(Write::KvPut {
            key: key.to_owned(),
            value,
        });
    }

    /// Now, by the core's clock.
    pub(crate) fn now_ms(&self) -> u64 {
        self.env.now_ms()
    }

    /// A random number that is no secret (the sync client's peer in `Hello`).
    pub(crate) fn random_u64(&self) -> u64 {
        let mut bytes = [0u8; 8];
        self.env.random(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    /// Reads the `backgrounds` of one course that was not read since the start or since it
    /// was last saved; answers whether more courses wait. One course per call, so the engine
    /// is held for one document at a time (a course not in memory is read for it and not
    /// kept).
    pub(crate) fn scan_for_blobs(&mut self) -> bool {
        let Some(doc) = self.blob_unscanned.pop_first() else {
            return false;
        };
        if self.catalogue.contains_key(&doc) {
            // A course that does not load names nothing; it is read again when it changes.
            let blobs = self
                .peek(doc)
                .map(|d| notebook::background_blobs(&d))
                .unwrap_or_default();
            self.blob_refs.insert(doc, blobs);
        } else {
            self.blob_refs.remove(&doc);
        }
        !self.blob_unscanned.is_empty()
    }

    /// Every blob a course of this device names as a page's background, each once: the files
    /// this device should hold and its home server should have (the trash included).
    pub(crate) fn blob_needs(&self) -> Vec<paigares_model::Hash> {
        let mut all: Vec<paigares_model::Hash> =
            self.blob_refs.values().flatten().copied().collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Notes where a blob this device lacks stands with the home server: `Some(true)` when
    /// the server does not have it either, `Some(false)` when it is being fetched, `None`
    /// when nothing is known (no connection).
    pub(crate) fn blob_wait(&mut self, blob: paigares_model::Hash, lacks: Option<bool>) {
        match lacks {
            Some(lacks) => self.blob_waits.insert(blob, lacks),
            None => self.blob_waits.remove(&blob),
        };
    }

    /// Nothing is known of any blob any more (the connection went).
    pub(crate) fn blob_waits_clear(&mut self) {
        self.blob_waits.clear();
    }

    /// A blob arrived: every course that names it is announced as changed, so that its
    /// windows draw the slides now.
    pub(crate) fn blob_arrived(&mut self, blob: paigares_model::Hash) -> Result<(), ApiError> {
        self.blob_waits.remove(&blob);
        let courses: Vec<DocId> = self
            .blob_refs
            .iter()
            .filter(|(_, blobs)| blobs.binary_search(&blob).is_ok())
            .map(|(course, _)| *course)
            .collect();
        self.begin();
        for course in courses {
            self.emit(Event::CourseChanged {
                course,
                session: None,
            });
        }
        self.end()
    }

    /// Calls `hook` after every group that saved a document, while the engine is busy: it
    /// must only pass the news on (wake the sync connection) and return.
    pub(crate) fn on_changed(&mut self, hook: Option<Box<dyn Fn() + Send>>) {
        self.changed_hook = hook;
    }
}

/// Most versions worked out by loading a document that wait to be noted in the storage, before
/// they are written on their own: an older database notes them in a few groups on its first
/// connection, not one save per document.
const UNNOTED_MAX: usize = 64;

/// What `writes` do to the versions the storage has noted, per document: the version noted
/// last, or `None` when the document was written (or deleted) after it.
pub(super) fn version_effect(writes: &[Write]) -> HashMap<DocId, Option<VersionVector>> {
    let mut effect = HashMap::new();
    for w in writes {
        match w {
            Write::Create { doc, .. } | Write::Append { doc, .. } | Write::Delete { doc } => {
                effect.insert(*doc, None);
            }
            Write::Version { doc, vv } => {
                effect.insert(*doc, decode_vv(vv));
            }
            _ => {}
        }
    }
    effect
}

/// An entry an import removed that may be written back ([`Engine::unlisted_ink`]).
struct Back {
    /// The root map of the entry: the library's courses, a course's pages or its lectures.
    map: &'static str,
    key: String,
    /// What the entry held before the import.
    value: LoroValue,
    /// For a page: the key of its lecture.
    section: Option<String>,
    /// For a lecture: a page with ink is still listed in it.
    kept_page: bool,
}

/// One write of an import to a key of a root map.
struct MapWrite {
    /// The change it came in (an index into the import's changes): it has one peer, and one
    /// commit is never split over two changes.
    change: usize,
    map: String,
    key: String,
    /// Set, or removed.
    set: bool,
}

/// The writes to root maps that `main` got since `from` (an import), one change after the
/// other, each in the order of its ops. `None` when the history cannot be read.
fn map_writes(main: &LoroDoc, from: &VersionVector) -> Option<Vec<MapWrite>> {
    use paigares_doc::loro::{ContainerID, JsonMapOp, JsonOpContent};
    let json = main
        .export_json_updates_without_peer_compression(from, &main.oplog_vv())
        .ok()?;
    let mut writes = Vec::new();
    for (change, c) in json.changes.iter().enumerate() {
        for op in &c.ops {
            let ContainerID::Root { name, .. } = &op.container else {
                continue;
            };
            let JsonOpContent::Map(write) = &op.content else {
                continue;
            };
            let (key, set) = match write {
                JsonMapOp::Insert { key, .. } => (key.clone(), true),
                JsonMapOp::Delete { key } => (key.clone(), false),
            };
            writes.push(MapWrite {
                change,
                map: name.to_string(),
                key,
                set,
            });
        }
    }
    Some(writes)
}

/// Whether one of the import's removals of the entry `back` deleted it for good. `None` when
/// the import holds no removal of the entry.
///
/// A removal is judged by what the removing device did, never by this device's own trash:
/// `purge` takes an entry out and then, in the same commit, its trash key, and has done so in
/// every build; when a lecture is purged, its pages go out first, then the lecture's entry and
/// the lecture's trash key. Undoing a creation removes the entry and no trash key after it. So
/// a removal is "for good" when the same peer, in the same change, removes the trash key of
/// the entry while the entry is out, or, for a page, the trash key of its lecture while both
/// are out. The lecture's trash key alone says nothing about a page: taking a lecture back
/// from the trash removes that key too.
///
/// Any such removal in the import keeps the entry gone, also when a removal by an undo comes
/// later in Loro's order: its device did not know of the deletion. Everything else brings the
/// entry back, on the safe side: a removal with no trash key after it, and a purge whose
/// trash key arrives in a later import (commits are not split, so that should not happen).
/// What this device itself moved to the trash is not looked at: the entry comes back and is
/// still in its trash.
fn removed_in_trash(writes: &[MapWrite], back: &Back, kind: DocKind) -> Option<bool> {
    let trash = match kind {
        DocKind::Library => library::TRASH,
        _ => notebook::TRASH,
    };
    let mut removed = false;
    // The entry, and the lecture of a page, are out: as the peer's change goes along. `writes`
    // holds one change after the other, each in the order of its ops.
    let (mut entry_out, mut lecture_out) = (false, false);
    let mut change = None;
    for w in writes {
        if change != Some(w.change) {
            change = Some(w.change);
            (entry_out, lecture_out) = (false, false);
        }
        if w.map == back.map && w.key == back.key {
            entry_out = !w.set;
            removed |= entry_out;
        } else if w.map == notebook::SECTIONS && back.section.as_ref() == Some(&w.key) {
            lecture_out = !w.set;
        } else if w.map == trash && !w.set && entry_out {
            let own = w.key == back.key;
            let lecture = lecture_out && back.section.as_ref() == Some(&w.key);
            if own || lecture {
                return Some(true);
            }
        }
    }
    removed.then_some(false)
}

impl Engine {
    /// Reads the versions the storage has noted (at the start, and after the documents were
    /// written again as a whole).
    pub(super) fn read_versions(&mut self) -> Result<(), ApiError> {
        self.versions = self
            .backing
            .versions()
            .map_err(storage)?
            .into_iter()
            .filter(|(id, _)| self.catalogue.contains_key(id))
            .filter_map(|(id, vv)| Some((id, decode_vv(&vv)?)))
            .collect();
        self.unnoted.clear();
        Ok(())
    }

    /// Adds to the writes of a group the version of every document it appended to (`saved`),
    /// read from the main replica, which holds exactly what the group stores; and the versions
    /// worked out by loading a document that the storage has not noted yet.
    pub(super) fn note_versions(&mut self, saved: &[DocId], writes: &mut Vec<Write>) {
        if writes.is_empty() {
            return;
        }
        let saved: BTreeSet<DocId> = saved.iter().copied().collect();
        for doc in &saved {
            // A deleted document is in neither.
            if self.catalogue.contains_key(doc)
                && let Some(loaded) = self.docs.get(doc)
            {
                writes.push(Write::Version {
                    doc: *doc,
                    vv: encode_vv(&loaded.doc.oplog_vv()),
                });
            }
        }
        for doc in self.unnoted.difference(&saved) {
            if self.catalogue.contains_key(doc)
                && let Some(vv) = self.versions.get(doc)
            {
                writes.push(Write::Version {
                    doc: *doc,
                    vv: encode_vv(vv),
                });
            }
        }
    }

    /// The storage applied writes with this effect on its noted versions
    /// ([`version_effect`]): memory follows.
    pub(super) fn versions_saved(&mut self, effect: HashMap<DocId, Option<VersionVector>>) {
        for (doc, vv) in effect {
            self.unnoted.remove(&doc);
            match vv {
                Some(vv) => self.versions.insert(doc, vv),
                None => self.versions.remove(&doc),
            };
        }
    }

    /// Holds the version the engine knows of `id` against the document just read from the
    /// storage, and corrects it when they differ. Nothing else ever looks at a noted version
    /// whose `seq` is right: a wrong one would keep the sync connection from asking for, or
    /// sending, what it leaves out, across restarts, without a sign. The correction is
    /// written at once, so it does not depend on a later save.
    pub(super) fn check_version(&mut self, id: DocId, stored: &LoroDoc) {
        let is = stored.oplog_vv();
        if self.versions.get(&id).is_none_or(|known| *known == is) {
            return;
        }
        eprintln!(
            "paigares-core: the version noted for document {id} was not that of the stored \
             document; corrected"
        );
        self.versions.insert(id, is);
        self.unnoted.insert(id);
        self.flush_versions();
    }

    /// The storage refused a group that wrote these documents. It says nothing of the group
    /// happened, but what the engine knows of their versions is not trusted on that word: they
    /// are worked out again from what is stored.
    pub(super) fn versions_in_doubt(&mut self, docs: impl Iterator<Item = DocId>) {
        for doc in docs {
            self.versions.remove(&doc);
            self.unnoted.remove(&doc);
        }
    }

    /// Writes the versions waiting in `unnoted`, on their own. A failure only leaves them
    /// waiting.
    fn flush_versions(&mut self) {
        let writes: Vec<Write> = self
            .unnoted
            .iter()
            .filter(|doc| self.catalogue.contains_key(doc))
            .filter_map(|doc| {
                Some(Write::Version {
                    doc: *doc,
                    vv: encode_vv(self.versions.get(doc)?),
                })
            })
            .collect();
        if writes.is_empty() || self.backing.apply(writes).is_ok() {
            self.unnoted.clear();
        }
    }

    /// Every document held here.
    pub(crate) fn held(&self) -> Vec<DocId> {
        let mut ids: Vec<DocId> = self.catalogue.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// The version of a document's main replica; `None` when it is not here.
    ///
    /// A document in memory answers itself. Any other answers from the version noted with its
    /// last save, without being loaded: a connection joins every document held, and loading
    /// each of a few hundred pages for it filled the memory far beyond the pages kept, so the
    /// next stroke's save had to evict and fold them all (issue 55). Only a document the
    /// storage has no version of (a database of an earlier build) is loaded, once, and not
    /// kept; its version is noted from then on.
    ///
    /// Called between groups only, when the main replicas are what the storage holds.
    pub(crate) fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        if !self.catalogue.contains_key(&doc) {
            return None;
        }
        if let Some(vv) = self.versions.get(&doc) {
            // The storage noted it with the document's last save, and memory holds the same.
            return Some(vv.clone());
        }
        let vv = match self.docs.get(&doc) {
            Some(loaded) => loaded.doc.oplog_vv(),
            None => self.load_checked(doc).ok()?.oplog_vv(),
        };
        self.versions.insert(doc, vv.clone());
        self.unnoted.insert(doc);
        if self.unnoted.len() >= UNNOTED_MAX {
            self.flush_versions();
        }
        Some(vv)
    }

    /// The main replica of a document for one look at it: from memory, or loaded and checked
    /// without being kept there. A version nobody knew is remembered, so the next look can do
    /// without the document.
    pub(super) fn peek(&mut self, doc: DocId) -> Result<LoroDoc, ApiError> {
        if let Some(loaded) = self.docs.get(&doc) {
            return Ok(loaded.doc.clone());
        }
        let stored = self.load_checked(doc)?;
        if let Entry::Vacant(unknown) = self.versions.entry(doc) {
            unknown.insert(stored.oplog_vv());
            self.unnoted.insert(doc);
        }
        Ok(stored)
    }

    /// What the holder of `since` lacks of `doc`.
    pub(crate) fn export_since(
        &mut self,
        doc: DocId,
        since: &VersionVector,
    ) -> Result<Vec<u8>, String> {
        let d = self.peek(doc).map_err(|e| e.to_string())?;
        d.export(ExportMode::updates(since))
            .map_err(|e| e.to_string())
    }

    /// Documents changed since the last call (by commands or imports), for the sync client.
    pub(crate) fn take_changed(&mut self) -> Vec<DocId> {
        std::mem::take(&mut self.changed).into_iter().collect()
    }

    /// Imports an update from another replica into the group being built.
    pub(crate) fn import_remote(&mut self, doc: DocId, bytes: &[u8]) -> Imported {
        match self.try_import(doc, bytes) {
            Ok(i) => i,
            Err(e) => {
                // Memory may be half-changed: the group is taken back at its end.
                self.batch.failed = Some(e.clone());
                Imported::Failed(e.to_string())
            }
        }
    }

    fn try_import(&mut self, doc: DocId, bytes: &[u8]) -> Result<Imported, ApiError> {
        let known = self.catalogue.get(&doc).copied();
        let base = match known {
            Some(_) => self.doc(doc)?,
            None => LoroDoc::new(),
        };
        let fork = match check_update(&base, bytes, paigares_sync::MAX_BATCH_BYTES) {
            Ok(f) => f,
            Err(Invalid::Pending) => return Ok(Imported::Pending),
            Err(e) => return Ok(Imported::Rejected(e.to_string())),
        };
        if fork.oplog_vv() == base.oplog_vv() {
            return Ok(Imported::Applied { changed: false });
        }
        let head = header(&fork).map_err(internal)?;
        let now = self.env.now_ms();
        let before = entries(&base, head.kind);
        let main = match known {
            Some(meta) => {
                if meta.kind != head.kind {
                    return Ok(Imported::Rejected(format!(
                        "the document is a {}, not a {}",
                        head.kind.as_str(),
                        meta.kind.as_str()
                    )));
                }
                base
            }
            None => {
                let mine = match head.kind {
                    DocKind::Library => doc == self.library,
                    DocKind::Private => doc == self.private,
                    DocKind::Notebook | DocKind::Page => true,
                };
                if !mine {
                    return Ok(Imported::Rejected(format!(
                        "a {} of another account",
                        head.kind.as_str()
                    )));
                }
                let parent = match head.kind {
                    DocKind::Page => page_notebook(&fork),
                    _ => None,
                };
                let main = LoroDoc::new();
                self.tick += 1;
                self.catalogue.insert(
                    doc,
                    DocMeta {
                        id: doc,
                        kind: head.kind,
                        parent,
                        tail_n: 0,
                        tail_bytes: 0,
                        rev: 0,
                        strokes: 0,
                        ink_bottom: 0.0,
                        updated: now,
                        hub_seq: 0,
                    },
                );
                self.docs.insert(
                    doc,
                    Loaded {
                        doc: main.clone(),
                        used: self.tick,
                        bounds: HashMap::new(),
                    },
                );
                self.batch.writes.push(Write::Create {
                    doc,
                    kind: head.kind,
                    parent,
                    at: now,
                });
                main
            }
        };
        let from = main.oplog_vv();
        self.batch.touched.insert(doc);
        self.batch.mutations += 1;
        let status = main.import(bytes).map_err(internal)?;
        if status.pending.is_some() {
            return Err(internal(format!(
                "document {doc}: an update passed its check but misses changes"
            )));
        }
        let data = main.export(ExportMode::updates(&from)).map_err(internal)?;
        self.appended(doc, data, 0, now);
        if matches!(head.kind, DocKind::Library | DocKind::Notebook) {
            // Its lists changed: entries may be back whose documents were deleted here.
            self.unscanned.insert(doc);
            let mut back = self.unlisted_ink(doc, head.kind, &before, &entries(&main, head.kind));
            if !back.is_empty() {
                // Only now, when something would come back, the history of the import is read:
                // an entry its remover deleted for good stays gone.
                let writes = map_writes(&main, &from);
                back.retain(|b| {
                    !writes
                        .as_deref()
                        .and_then(|w| removed_in_trash(w, b, head.kind))
                        .unwrap_or(false)
                });
                // A lecture comes back only for a page that does.
                let pages: BTreeSet<String> = back
                    .iter()
                    .filter(|b| b.map == notebook::PAGE_INDEX)
                    .filter_map(|b| b.section.clone())
                    .collect();
                back.retain(|b| {
                    b.map != notebook::SECTIONS || b.kept_page || pages.contains(&b.key)
                });
            }
            if !back.is_empty() {
                self.direct(doc, |d| {
                    for b in &back {
                        map_set(d, b.map, &b.key, Some(&b.value))?;
                    }
                    Ok(())
                })?;
            }
        }
        let changes = diff(doc, &before, &entries(&main, head.kind));
        if head.kind == DocKind::Page && changes.iter().any(|c| super::is_ink_map(c.slot.map)) {
            self.bump_page(doc)?;
        }
        self.announce(None, &changes)?;
        if doc == self.private {
            let prefs = self.prefs()?;
            self.emit(Event::PrefsChanged { prefs });
        }
        Ok(Imported::Applied { changed: true })
    }

    /// The entries an import took out of a library or a course on which ink held here hangs:
    /// a course of the library, a page of a course, or the lecture of such a page. They are
    /// candidates to be written back. Whether each comes back is decided from the history of
    /// the import ([`removed_in_trash`]):
    ///
    /// - removed by a purge: its owner deleted it for good, and it stays gone, also when "to
    ///   the trash" and "delete for good" arrive in one import, and also when an undo of its
    ///   creation by a device that was away arrives with it.
    /// - removed otherwise: another device undid the creation while it did not know of the ink
    ///   (an undo takes a creation back only while it is empty, as far as that device sees).
    ///   The entry is written again, so the ink stays where its owner finds it, on every
    ///   device: in the list, or in the trash if this device had moved it there.
    fn unlisted_ink(
        &mut self,
        doc: DocId,
        kind: DocKind,
        before: &Entries,
        after: &Entries,
    ) -> Vec<Back> {
        let gone = |map: &'static str| -> Vec<(String, LoroValue)> {
            before
                .iter()
                .filter(|((m, k), _)| *m == map && !after.contains_key(&(map, k.clone())))
                .map(|((_, k), v)| (k.clone(), v.clone()))
                .collect()
        };
        let mut back = Vec::new();
        match kind {
            DocKind::Library => {
                for (key, value) in gone(library::COURSES) {
                    let Some(course) = parse_id_key(&key).map(DocId) else {
                        continue;
                    };
                    let pages: Vec<DocId> = self
                        .catalogue
                        .values()
                        .filter(|m| m.parent == Some(course))
                        .map(|m| m.id)
                        .collect();
                    if self.catalogue.contains_key(&course)
                        && pages.into_iter().any(|p| self.has_ink(p))
                    {
                        back.push(Back {
                            map: library::COURSES,
                            key,
                            value,
                            section: None,
                            kept_page: false,
                        });
                    }
                }
            }
            DocKind::Notebook => {
                let section_of = |v: &LoroValue| {
                    from_value::<notebook::PageEntry>(v).map(|e| id_key(e.section.0))
                };
                for (key, value) in gone(notebook::PAGE_INDEX) {
                    let Some(page) = parse_id_key(&key).map(DocId) else {
                        continue;
                    };
                    if self
                        .catalogue
                        .get(&page)
                        .is_some_and(|m| m.parent == Some(doc))
                        && self.has_ink(page)
                    {
                        back.push(Back {
                            map: notebook::PAGE_INDEX,
                            section: section_of(&value),
                            key,
                            value,
                            kept_page: false,
                        });
                    }
                }
                let gone_sections = gone(notebook::SECTIONS);
                // Lectures that went while a page with ink is still listed in them.
                let mut kept: BTreeSet<String> = BTreeSet::new();
                if !gone_sections.is_empty() {
                    let listed: Vec<(String, LoroValue)> = after
                        .iter()
                        .filter(|((m, _), _)| *m == notebook::PAGE_INDEX)
                        .map(|((_, k), v)| (k.clone(), v.clone()))
                        .collect();
                    for (k, v) in listed {
                        let Some(page) = parse_id_key(&k).map(DocId) else {
                            continue;
                        };
                        // Only pages of a lecture that went are looked at.
                        let Some(section) = section_of(&v) else {
                            continue;
                        };
                        if gone_sections.iter().any(|(k, _)| *k == section)
                            && self.catalogue.contains_key(&page)
                            && self.has_ink(page)
                        {
                            kept.insert(section);
                        }
                    }
                }
                for (key, value) in gone_sections {
                    back.push(Back {
                        map: notebook::SECTIONS,
                        kept_page: kept.contains(&key),
                        key,
                        value,
                        section: None,
                    });
                }
            }
            DocKind::Page | DocKind::Private => {}
        }
        back
    }

    /// Looks through one list (the library, or a course) that was not looked through since
    /// the start or since an import changed it, for documents it names that this device does
    /// not hold. `None` when no list is left. This device deleted its copy as an empty
    /// leftover of an undone creation, and another device, which had ink in it, brought the
    /// entry back: the sync client asks the server for the document. One list per call, so
    /// the engine is held for one document at a time (a course not in memory is read for it,
    /// once per run, and not kept).
    pub(crate) fn scan_for_missing(&mut self) -> Option<Vec<DocId>> {
        let doc = self.unscanned.pop_first()?;
        let Some(meta) = self.catalogue.get(&doc).copied() else {
            return Some(Vec::new());
        };
        let Ok(d) = self.peek(doc) else {
            return Some(Vec::new());
        };
        let listed: Vec<DocId> = match meta.kind {
            DocKind::Library => library::courses(&d).into_iter().map(|(c, _)| c).collect(),
            DocKind::Notebook => notebook::pages(&d).into_iter().map(|(p, _)| p).collect(),
            DocKind::Page | DocKind::Private => Vec::new(),
        };
        Some(
            listed
                .into_iter()
                .filter(|id| !self.catalogue.contains_key(id))
                .collect(),
        )
    }

    /// Who this installation is.
    pub(crate) fn account(&self) -> Account {
        Account {
            user: self.user,
            library: self.library,
            private: self.private,
        }
    }

    /// Whether every peer that wrote `doc` belongs to this device: a document nobody else has
    /// seen. Documents from another device are never swept as leftovers here; their course may
    /// simply not have arrived yet.
    pub(crate) fn only_mine(&mut self, doc: DocId) -> bool {
        let Ok(d) = self.doc(doc) else {
            return true;
        };
        let me = self.device.to_string();
        map_entries(&d, key::PEERS).iter().all(|(_, v)| match v {
            LoroValue::Map(m) => m.get(key::DEVICE).and_then(as_str) == Some(me.as_str()),
            _ => true,
        })
    }

    /// Makes this device part of `account` at pairing: its courses join the account's library,
    /// its preferences the account's private document, and documents it wrote under its own
    /// person are written again under the account's (same ids and content, new history). Only
    /// for data that never left this device. Answers whether anything changed.
    pub(crate) fn adopt(&mut self, account: Account) -> Result<bool, ApiError> {
        if account == self.account() {
            return Ok(false);
        }
        let old = self.account();
        let now = self.env.now_ms();
        let old_lib = self.library()?;
        let old_private = self.doc(old.private)?;
        let mut writes = Vec::new();
        let mut fresh: Vec<(DocId, DocKind, Option<DocId>, LoroDoc)> = Vec::new();

        let lib = library::new_library(account.user, now).map_err(internal)?;
        // Every map a document has moves, whatever its kind lists: a list written by hand forgot
        // the courses of the 0.3 import (issue 47) and the slides of a course.
        for map in content_maps(&old_lib) {
            for (k, v) in map_entries(&old_lib, &map) {
                map_set(&lib, &map, &k, Some(&v)).map_err(internal)?;
            }
        }
        fresh.push((account.library, DocKind::Library, None, lib));
        let private_doc = private::new_private(account.user, now).map_err(internal)?;
        for map in content_maps(&old_private) {
            for (k, v) in map_entries(&old_private, &map) {
                map_set(&private_doc, &map, &k, Some(&v)).map_err(internal)?;
            }
        }
        fresh.push((account.private, DocKind::Private, None, private_doc));

        // Courses and pages written under this device's own person.
        let old_user = old.user.to_string();
        let new_user = account.user.to_string();
        let mut others: Vec<DocMeta> = self
            .catalogue
            .values()
            .filter(|m| matches!(m.kind, DocKind::Notebook | DocKind::Page))
            .copied()
            .collect();
        others.sort_unstable_by_key(|m| m.id);
        for meta in others {
            let d = self.doc(meta.id)?;
            let copy = new_doc(meta.kind).map_err(internal)?;
            let meta_map = std::iter::once(key::META.to_owned());
            for map in meta_map.chain(content_maps(&d)) {
                for (k, v) in map_entries(&d, &map) {
                    if map == key::META && (k == key::KIND || k == key::SCHEMA) {
                        continue;
                    }
                    let v = match &v {
                        LoroValue::String(s) if s.as_str() == old_user => {
                            LoroValue::from(new_user.clone())
                        }
                        _ => v,
                    };
                    map_set(&copy, &map, &k, Some(&v)).map_err(internal)?;
                }
            }
            if let Some(schema) = map_get(&d, key::META, key::SCHEMA) {
                map_set(&copy, key::META, key::SCHEMA, Some(&schema)).map_err(internal)?;
            }
            if meta.kind == DocKind::Page {
                for (k, v) in map_entries(&copy, page::INK_AUTHOR) {
                    if page::decode_author(&v) == Some(old.user) {
                        map_set(
                            &copy,
                            page::INK_AUTHOR,
                            &k,
                            Some(&page::encode_author(account.user)),
                        )
                        .map_err(internal)?;
                    }
                }
            }
            fresh.push((meta.id, meta.kind, meta.parent, copy));
        }

        // The same documents again: their entries in the search index are written with them.
        let mut checked = HashSet::new();
        for (id, kind, parent, doc) in &fresh {
            ensure_peer(doc, account.user, self.device).map_err(internal)?;
            doc.commit();
            if self.catalogue.contains_key(id) {
                writes.push(Write::Delete { doc: *id });
            }
            writes.push(Write::Create {
                doc: *id,
                kind: *kind,
                parent: *parent,
                at: now,
            });
            writes.push(Write::Append {
                doc: *id,
                data: doc.export(ExportMode::all_updates()).map_err(internal)?,
                peer: doc.peer_id(),
                at: now,
            });
            writes.push(Write::Version {
                doc: *id,
                vv: encode_vv(&doc.oplog_vv()),
            });
            // The same course or page under the account: its summary stays what the lists
            // showed, or `page.list` would call every written page empty until its next
            // stroke (issue 47).
            if let Some(m) = self.catalogue.get(id)
                && m.kind == *kind
                && matches!(kind, DocKind::Notebook | DocKind::Page)
            {
                writes.push(Write::Summary {
                    doc: *id,
                    rev: m.rev,
                    strokes: m.strokes,
                    ink_bottom: m.ink_bottom,
                    updated: m.updated,
                });
            }
            writes.push(Engine::index_write(*id, *kind, *parent, doc));
            checked.insert(*id);
        }
        for gone in [old.library, old.private] {
            if gone != account.library && gone != account.private {
                writes.push(Write::Delete { doc: gone });
            }
        }
        let identity = Identity {
            user: account.user,
            device: self.device,
            library: account.library,
            private: account.private,
        };
        writes.push(Write::KvPut {
            key: IDENTITY_KEY.to_owned(),
            value: serde_json::to_vec(&identity).map_err(internal)?,
        });
        self.save(writes, &checked).map_err(storage)?;

        // Memory follows the disk: the catalogue from the backing, documents and sessions fresh.
        self.catalogue = self
            .backing
            .catalogue()
            .map_err(storage)?
            .into_iter()
            .map(|m| (m.id, m))
            .collect();
        self.docs.clear();
        self.made = super::typeset::Made::default();
        for s in self.sessions.values_mut() {
            s.replicas.clear();
            s.journal = Journal::default();
        }
        (self.user, self.library, self.private) = (account.user, account.library, account.private);
        self.changed.extend(self.catalogue.keys().copied());
        self.emit(Event::LibraryChanged);
        self.emit(Event::TrashChanged);
        let prefs = self.prefs()?;
        self.emit(Event::PrefsChanged { prefs });
        let sessions: Vec<_> = self.sessions.keys().copied().collect();
        for session in sessions {
            let undo = self.undo_state(session);
            self.emit(Event::UndoChanged { session, undo });
        }
        Ok(true)
    }
}
