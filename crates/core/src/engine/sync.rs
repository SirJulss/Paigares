//! The engine's side of sync on a device: versions, exports and imports of main replicas, the
//! documents changed since the sync client last asked, and adopting an account at pairing.
//!
//! An import is checked on a fork with the same validators as a load ([`check_update`]); only
//! then does it reach the main replica. It is saved like a command (one group, durable before
//! the answer), and announced with events without a session, so every window refreshes. Session
//! replicas catch up from the main replica before their next write, and undo leaves keys whose
//! last writer is now another device (ADR-0038, rule 2).

use std::collections::{BTreeSet, HashMap, HashSet};

use paigares_doc::loro::{ExportMode, LoroDoc, LoroValue, VersionVector};
use paigares_doc::validate::{Invalid, check_update};
use paigares_doc::value::{as_str, map_entries, map_get, map_set};
use paigares_doc::{
    DocKind, ensure_peer, header, key, library, new_doc, page, page_notebook, private,
};
use paigares_model::ops::Event;
use paigares_model::{ApiError, DocId};

use super::{Engine, IDENTITY_KEY, Identity, Loaded, internal, storage};
use crate::backing::{DocMeta, Write};
use crate::journal::{ALONE, Change, Journal, Slot};
use crate::sync::{Account, Imported};

/// The root maps of a document kind, `meta` first.
fn maps(kind: DocKind) -> impl Iterator<Item = &'static str> {
    std::iter::once(key::META).chain(kind.containers().iter().copied())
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

    /// Calls `hook` after every group that saved a document, while the engine is busy: it
    /// must only pass the news on (wake the sync connection) and return.
    pub(crate) fn on_changed(&mut self, hook: Option<Box<dyn Fn() + Send>>) {
        self.changed_hook = hook;
    }
}

impl Engine {
    /// Every document held here.
    pub(crate) fn held(&self) -> Vec<DocId> {
        let mut ids: Vec<DocId> = self.catalogue.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// The version of a document's main replica; `None` when it is not here.
    pub(crate) fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        if !self.catalogue.contains_key(&doc) {
            return None;
        }
        self.doc(doc).ok().map(|d| d.oplog_vv())
    }

    /// What the holder of `since` lacks of `doc`.
    pub(crate) fn export_since(
        &mut self,
        doc: DocId,
        since: &VersionVector,
    ) -> Result<Vec<u8>, String> {
        let d = self.doc(doc).map_err(|e| e.to_string())?;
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
        for map in [library::COURSES, library::TRASH] {
            for (k, v) in map_entries(&old_lib, map) {
                map_set(&lib, map, &k, Some(&v)).map_err(internal)?;
            }
        }
        fresh.push((account.library, DocKind::Library, None, lib));
        let private_doc = private::new_private(account.user, now).map_err(internal)?;
        for map in [private::PREFS, private::POSITIONS] {
            for (k, v) in map_entries(&old_private, map) {
                map_set(&private_doc, map, &k, Some(&v)).map_err(internal)?;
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
            for map in maps(meta.kind) {
                for (k, v) in map_entries(&d, map) {
                    if map == key::META && (k == key::KIND || k == key::SCHEMA) {
                        continue;
                    }
                    let v = match &v {
                        LoroValue::String(s) if s.as_str() == old_user => {
                            LoroValue::from(new_user.clone())
                        }
                        _ => v,
                    };
                    map_set(&copy, map, &k, Some(&v)).map_err(internal)?;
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
