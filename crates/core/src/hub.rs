//! The core in the role hub: the home server's documents behind the sync protocol.
//!
//! [`HubCore`] is what [`paigares_sync::Hub`] stores into: every batch is checked on a fork
//! ([`paigares_sync::validate::check_batch`]: shape, page limits, peer binding, `ink_author`),
//! then imported, saved with the next `hub_seq` in one atomic write, and only then
//! acknowledged. Documents load on first use and at most 256 stay in memory (plan, "Pflege").
//! The version of each is noted in the same write, so a device that connects is answered
//! without loading what it already has.
//!
//! The account, pairing and devices are here too ([`accounts`], commands of
//! [`paigares_model::hub`]). Test 2 has one account, so every document is the owner's; access
//! control per course and the server's purge come with collaboration after v1.0.
//!
//! What survives a restart: the documents with their `hub_seq`, the account, the devices with
//! their token hashes, and the peer table (which person each Loro peer is bound to), saved in
//! the same write as the batch that bound the peer. What does not need to: a client's version
//! vector is learned again from its `Join` on every connection. Pairing codes and the failure counts of
//! the exchange live in memory; a restart voids the codes, as in 0.3.

mod accounts;

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use paigares_doc::loro::{ExportMode, LoroDoc};
use paigares_doc::validate::{Invalid, check_doc};
use paigares_doc::{DocKind, notebook};
use paigares_model::{ApiError, DocId, Hash, Role, UserId};
use paigares_sync::link::{decode_vv, encode_vv};
use paigares_sync::validate::{Limits, Rejection, check_batch};
use paigares_sync::{Author, HubStore, Imported, Source, VersionVector};

use crate::backing::{Backing, BackingError, BlobSink, DocMeta, Write};
use crate::engine::internal;
use crate::env::Env;
use accounts::{Accounts, PEERS_KEY, decode_peers, encode_peers};

/// The file name of the server's database inside its data directory (architecture §5.1).
pub const HUB_DATABASE_FILE: &str = "paigares.sqlite";

/// Tunables of a hub; the defaults are the plan's values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HubOptions {
    /// A document gets a snapshot after this many updates.
    pub snapshot_updates: u32,
    /// ... or after this many bytes of updates.
    pub snapshot_bytes: u64,
    /// Documents kept in memory.
    pub max_loaded: usize,
    /// The batch and page limits.
    pub limits: Limits,
}

impl Default for HubOptions {
    fn default() -> HubOptions {
        HubOptions {
            snapshot_updates: 500,
            snapshot_bytes: 1024 * 1024,
            max_loaded: 256,
            limits: Limits::default(),
        }
    }
}

struct HubDoc {
    doc: LoroDoc,
    /// Stored bytes: the snapshot and the updates after it.
    size: u64,
    used: u64,
}

/// The documents of a home server.
pub struct HubCore {
    backing: Box<dyn Backing>,
    env: Arc<dyn Env>,
    opts: HubOptions,
    catalogue: HashMap<DocId, DocMeta>,
    docs: HashMap<DocId, HubDoc>,
    head: u64,
    /// The run of `head`: random on every open, because the storage may be a restored backup
    /// whose counter went back (the protocol's `Welcome::epoch`).
    epoch: u64,
    /// Peers bound to a person by their first batch.
    bound: HashMap<u64, UserId>,
    tick: u64,
    accounts: Accounts,
    /// The blobs each course names, with the `hub_seq` they were read at
    /// ([`HubCore::blob_referenced`]).
    blob_refs: HashMap<DocId, (u64, Vec<Hash>)>,
    /// The version of documents as they are stored, for those the hub knows it of.
    versions: HashMap<DocId, VersionVector>,
    /// Documents whose entry in `versions` the storage has not noted yet.
    unnoted: BTreeSet<DocId>,
}

/// Most versions worked out by loading a document that wait to be noted in the storage: an
/// older database notes them in a few groups when the first device connects.
const UNNOTED_MAX: usize = 64;

impl std::fmt::Debug for HubCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HubCore")
            .field("docs", &self.catalogue.len())
            .field("head", &self.head)
            .finish()
    }
}

fn storage(e: BackingError) -> String {
    e.to_string()
}

impl HubCore {
    /// Opens the hub on its storage.
    pub fn open(
        mut backing: Box<dyn Backing>,
        env: Arc<dyn Env>,
        opts: HubOptions,
    ) -> Result<HubCore, ApiError> {
        let catalogue: HashMap<DocId, DocMeta> = backing
            .catalogue()
            .map_err(internal)?
            .into_iter()
            .map(|m| (m.id, m))
            .collect();
        let head = catalogue.values().map(|m| m.hub_seq).max().unwrap_or(0);
        let versions = backing
            .versions()
            .map_err(internal)?
            .into_iter()
            .filter(|(id, _)| catalogue.contains_key(id))
            .filter_map(|(id, vv)| Some((id, decode_vv(&vv)?)))
            .collect();
        let accounts = Accounts::load(backing.as_mut())?;
        let bound = match backing.kv_get(PEERS_KEY).map_err(internal)? {
            Some(bytes) => decode_peers(&bytes)
                .map_err(internal)?
                .into_iter()
                .collect(),
            None => HashMap::new(),
        };
        let mut bytes = [0u8; 8];
        env.random(&mut bytes);
        // 0 is the epoch of a client that never met a server.
        let epoch = u64::from_le_bytes(bytes).max(1);
        Ok(HubCore {
            backing,
            env,
            opts,
            catalogue,
            docs: HashMap::new(),
            head,
            epoch,
            bound,
            tick: 0,
            accounts,
            blob_refs: HashMap::new(),
            versions,
            unnoted: BTreeSet::new(),
        })
    }

    /// Opens the hub on `<dir>/paigares.sqlite`, creating the directory and the database.
    #[cfg(feature = "native")]
    pub fn open_dir(dir: &std::path::Path) -> Result<HubCore, ApiError> {
        // A restore that stopped between its two renames is finished, never replaced by an
        // empty hub (`crate::backup`).
        crate::backup::finish_restore(dir)?;
        crate::private_dir(dir).map_err(internal)?;
        // Before anything is written; fails while a restore replaces the directory.
        let lock = crate::backup::lock_data_dir(dir)?;
        let backing = crate::SqliteBacking::open(&dir.join(HUB_DATABASE_FILE))
            .map_err(internal)?
            .holding(lock);
        HubCore::open(
            Box::new(backing),
            Arc::new(crate::SystemEnv),
            HubOptions::default(),
        )
    }

    /// The person a Loro peer is bound to, if it sent a batch.
    pub fn bound(&self, peer: u64) -> Option<UserId> {
        self.bound.get(&peer).copied()
    }

    /// The blob store as a handle that works without the hub, so that a transfer never runs
    /// under the hub's lock; `None` for storage without blobs.
    pub fn blobs(&mut self) -> Option<Arc<dyn BlobSink>> {
        self.backing.blob_sink()
    }

    /// Whether a course on this hub shows `hash` as the background of one of its pages (the
    /// trash included): only such a blob may be read. What the courses name is read from the
    /// documents themselves and kept per course until the course changes, so the answer cannot
    /// drift from them; a course that does not load names nothing.
    pub fn blob_referenced(&mut self, hash: &Hash) -> bool {
        let stale: Vec<(DocId, u64)> = self
            .catalogue
            .values()
            .filter(|m| m.kind == DocKind::Notebook)
            .filter(|m| {
                self.blob_refs
                    .get(&m.id)
                    .is_none_or(|(seq, _)| *seq != m.hub_seq)
            })
            .map(|m| (m.id, m.hub_seq))
            .collect();
        for (id, seq) in stale {
            let blobs = match self.load(id) {
                Ok(d) => notebook::background_blobs(&d.doc),
                Err(_) => Vec::new(),
            };
            self.blob_refs.insert(id, (seq, blobs));
        }
        self.blob_refs
            .values()
            .any(|(_, blobs)| blobs.binary_search(hash).is_ok())
    }

    /// Every document held, by id.
    pub fn held(&self) -> Vec<DocId> {
        let mut ids: Vec<DocId> = self.catalogue.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    fn load(&mut self, id: DocId) -> Result<&HubDoc, String> {
        self.tick += 1;
        if !self.docs.contains_key(&id) {
            let meta = self
                .catalogue
                .get(&id)
                .copied()
                .ok_or_else(|| format!("document {id} is not here"))?;
            let stored = self
                .backing
                .load(id)
                .map_err(storage)?
                .ok_or_else(|| format!("document {id} has no data"))?;
            let doc = LoroDoc::new();
            let mut size = 0u64;
            if let Some(snapshot) = &stored.snapshot {
                size += snapshot.len() as u64;
                doc.import(snapshot).map_err(|e| e.to_string())?;
            }
            if !stored.updates.is_empty() {
                size += stored.updates.iter().map(|u| u.len() as u64).sum::<u64>();
                let status = doc
                    .import_batch(&stored.updates)
                    .map_err(|e| e.to_string())?;
                if status.pending.is_some() {
                    return Err(format!("document {id} misses updates"));
                }
            }
            check_doc(&doc, Some(meta.kind)).map_err(|e| format!("document {id}: {e}"))?;
            self.note(id, doc.oplog_vv());
            self.evict();
            self.docs.insert(
                id,
                HubDoc {
                    doc,
                    size,
                    used: self.tick,
                },
            );
        }
        let tick = self.tick;
        let entry = self
            .docs
            .get_mut(&id)
            .ok_or_else(|| format!("document {id} is not loaded"))?;
        entry.used = tick;
        Ok(entry)
    }

    /// The version of a document just read from the storage: remembered when it was not known,
    /// corrected when the noted one was wrong (a wrong one would keep the hub from sending or
    /// asking for what it leaves out).
    fn note(&mut self, id: DocId, is: VersionVector) {
        if self.versions.get(&id) == Some(&is) {
            return;
        }
        if self.versions.insert(id, is).is_some() {
            eprintln!(
                "paigares-core: the version noted for document {id} was not that of the stored \
                 document; corrected"
            );
        }
        self.unnoted.insert(id);
        // While the storage takes no writes, only every so many documents try again.
        if self.unnoted.len().is_multiple_of(UNNOTED_MAX) {
            self.flush_versions();
        }
    }

    /// What notes the versions waiting in `unnoted`.
    fn waiting_versions(&self) -> impl Iterator<Item = Write> {
        self.unnoted.iter().filter_map(|doc| {
            Some(Write::Version {
                doc: *doc,
                vv: encode_vv(self.versions.get(doc)?),
            })
        })
    }

    /// Writes the versions waiting in `unnoted`. A failure only leaves them waiting.
    fn flush_versions(&mut self) {
        let writes: Vec<Write> = self.waiting_versions().collect();
        if writes.is_empty() || self.backing.apply(writes).is_ok() {
            self.unnoted.clear();
        }
    }

    fn evict(&mut self) {
        while self.docs.len() >= self.opts.max_loaded.max(1) {
            let Some(oldest) = self
                .docs
                .iter()
                .min_by_key(|(_, d)| d.used)
                .map(|(k, _)| *k)
            else {
                break;
            };
            self.docs.remove(&oldest);
        }
    }

    /// Every document's row, for backups and tools.
    pub fn catalogue(&self) -> Vec<DocMeta> {
        let mut rows: Vec<DocMeta> = self.catalogue.values().copied().collect();
        rows.sort_unstable_by_key(|m| m.id);
        rows
    }

    /// The whole history of a document in one blob, for checks, backups and tools.
    pub fn snapshot(&mut self, id: DocId) -> Result<Vec<u8>, String> {
        let d = self.load(id)?;
        d.doc
            .export(ExportMode::all_updates())
            .map_err(|e| e.to_string())
    }

    fn store(&mut self, doc: DocId, bytes: &[u8], author: &Author) -> Result<Imported, String> {
        let known = self.catalogue.get(&doc).copied();
        let (base, size) = match known {
            Some(_) => {
                let d = self.load(doc)?;
                (Some(d.doc.clone()), d.size)
            }
            None => (None, 0),
        };
        let bound = &self.bound;
        let checked = match check_batch(
            base.as_ref(),
            bytes,
            author,
            &|p| bound.get(&p).copied(),
            size,
            &self.opts.limits,
        ) {
            Ok(c) => c,
            Err(Rejection::Invalid(Invalid::Pending)) => return Ok(Imported::Pending),
            Err(e) => return Ok(Imported::Rejected(e.to_string())),
        };
        if !checked.changed {
            return Ok(Imported::Applied { changed: false });
        }
        let now = self.env.now_ms();
        let main = base.unwrap_or_default();
        let from = main.oplog_vv();
        let status = main.import(bytes).map_err(|e| e.to_string())?;
        if status.pending.is_some() {
            return Err(format!("document {doc}: a checked batch misses changes"));
        }
        let data = main
            .export(ExportMode::updates(&from))
            .map_err(|e| e.to_string())?;
        let seq = self.head + 1;
        let mut writes = Vec::new();
        if known.is_none() {
            writes.push(Write::Create {
                doc,
                kind: checked.kind,
                parent: checked.parent,
                at: now,
            });
        }
        writes.push(Write::Append {
            doc,
            data: data.clone(),
            peer: 0,
            at: now,
        });
        writes.push(Write::HubSeq { doc, seq });
        // What waits is noted along the way; this document's new version comes after it.
        writes.extend(self.waiting_versions());
        let version = main.oplog_vv();
        writes.push(Write::Version {
            doc,
            vv: encode_vv(&version),
        });
        // A peer is bound in the same write as its first batch, so a restart never forgets a
        // binding that a stored change relies on.
        let fresh: Vec<u64> = checked
            .peers
            .iter()
            .copied()
            .filter(|p| !self.bound.contains_key(p))
            .collect();
        if !fresh.is_empty() {
            let user = author.user;
            let table = self.bound.iter().chain(fresh.iter().map(|p| (p, &user)));
            writes.push(Write::KvPut {
                key: PEERS_KEY.to_owned(),
                value: encode_peers(table),
            });
        }
        if let Err(e) = self.backing.apply(writes) {
            // The replica in memory ran ahead of the disk: read it again next time.
            self.docs.remove(&doc);
            self.versions.remove(&doc);
            self.unnoted.remove(&doc);
            return Ok(Imported::Failed(storage(e)));
        }
        self.head = seq;
        self.versions.insert(doc, version);
        self.unnoted.clear();
        for p in checked.peers {
            self.bound.entry(p).or_insert(author.user);
        }
        let meta = self.catalogue.entry(doc).or_insert(DocMeta {
            id: doc,
            kind: checked.kind,
            parent: checked.parent,
            tail_n: 0,
            tail_bytes: 0,
            rev: 0,
            strokes: 0,
            ink_bottom: 0.0,
            updated: now,
            hub_seq: seq,
        });
        meta.tail_n += 1;
        meta.tail_bytes += data.len() as u64;
        meta.updated = now;
        meta.hub_seq = seq;
        let compact = meta.tail_n >= self.opts.snapshot_updates
            || meta.tail_bytes >= self.opts.snapshot_bytes;
        self.tick += 1;
        let size = size + data.len() as u64;
        self.evict_unless(doc);
        self.docs.insert(
            doc,
            HubDoc {
                doc: main.clone(),
                size,
                used: self.tick,
            },
        );
        if compact
            && let Ok(snapshot) = main.export(ExportMode::all_updates())
            && self.backing.compact(doc, &snapshot).is_ok()
        {
            if let Some(m) = self.catalogue.get_mut(&doc) {
                (m.tail_n, m.tail_bytes) = (0, 0);
            }
            if let Some(d) = self.docs.get_mut(&doc) {
                d.size = snapshot.len() as u64;
            }
        }
        Ok(Imported::Applied { changed: true })
    }

    fn evict_unless(&mut self, keep: DocId) {
        if !self.docs.contains_key(&keep) {
            self.evict();
        }
    }
}

impl Source for HubCore {
    fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        if !self.catalogue.contains_key(&doc) {
            return None;
        }
        if let Some(vv) = self.versions.get(&doc) {
            return Some(vv.clone());
        }
        self.load(doc).ok().map(|d| d.doc.oplog_vv())
    }

    fn export(&mut self, doc: DocId, since: &VersionVector) -> Result<Vec<u8>, String> {
        let d = self.load(doc)?;
        d.doc
            .export(ExportMode::updates(since))
            .map_err(|e| e.to_string())
    }
}

impl HubStore for HubCore {
    fn head(&mut self) -> u64 {
        self.head
    }

    fn epoch(&mut self) -> u64 {
        self.epoch
    }

    fn changes(&mut self, _user: UserId, since: u64, limit: usize) -> Vec<(DocId, u64)> {
        let mut list: Vec<(DocId, u64)> = self
            .catalogue
            .values()
            .filter(|m| m.hub_seq > since)
            .map(|m| (m.id, m.hub_seq))
            .collect();
        list.sort_unstable_by_key(|(_, s)| *s);
        list.truncate(limit);
        list
    }

    fn role(&mut self, user: UserId, _doc: DocId) -> Option<Role> {
        // One account in Test 2: every document is the owner's. Without an account no device
        // is paired, so nobody connects (the simulator signs its devices in without one).
        match self.accounts.owner() {
            Some(owner) if owner != user => None,
            _ => Some(Role::Owner),
        }
    }

    fn import(&mut self, doc: DocId, bytes: &[u8], author: &Author) -> Imported {
        match self.store(doc, bytes, author) {
            Ok(i) => i,
            Err(e) => {
                self.docs.remove(&doc);
                Imported::Failed(e)
            }
        }
    }

    fn seq(&mut self, doc: DocId) -> u64 {
        self.catalogue.get(&doc).map_or(0, |m| m.hub_seq)
    }
}
