//! The engine: main replicas, session replicas, the group of commands being saved, and events.
//!
//! - **Main replicas.** One Loro document per open document, loaded from the backing on first
//!   use and checked by the validators. The catalogue (kind, course, page summary, last change
//!   of every document) is always in memory, so lists never load pages.
//! - **Session replicas.** A session (a window) edits its own copy of a document under its own
//!   Loro peer. A command writes there, commits once, and the main replica imports that update;
//!   the same update bytes go to the backing. Other sessions pick it up from the main replica
//!   before their next write.
//! - **Groups.** [`Engine::begin`], any number of [`Engine::exec`], [`Engine::end`]: all writes
//!   of the group go to the backing in one atomic call, and nothing leaves the engine (answers,
//!   events) before that call returned. If it fails, the documents the group touched are
//!   dropped from memory and read again from the backing, the journals are put back, and every
//!   command of the group fails: memory never runs ahead of the disk.

mod export;
#[cfg(feature = "native")]
pub(crate) use export::{Destination, PageInk, Prepared};
#[cfg(feature = "native")]
mod import;
mod ink;
mod pdf;
pub use pdf::{DroppedFile, open_dropped};
pub(crate) use pdf::{copy_pdf, read_range};
mod read;
mod search;
mod slides;
pub use search::SLICE_LINES;
pub(crate) mod reader;
mod sync;
pub(crate) mod typeset;
mod undo;
mod write;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use paigares_doc::loro::{ExportMode, LoroDoc, LoroValue, VersionVector};
use paigares_doc::validate::check_doc;
use paigares_doc::value::{map_get, map_set};
use paigares_doc::{DocKind, ensure_peer, library, notebook, page, private};
use paigares_model::ops::{
    Call, Event, FingerMode, InkDelta, Language, PenHelper, Prefs, Topic, UndoState,
};
use paigares_model::wire::{Binary, CallFrame};
use paigares_model::{
    ApiError, DocId, ErrorCode, Hash, Id, IdGenerator, SessionId, StrokeId, UserId,
};
use paigares_model::{ExportFormat, ReadingRoute, TypesetView};
use serde::{Deserialize, Serialize};

use crate::backing::{Backing, BackingError, DocMeta, IndexDoc, Write};
use crate::bounds::Bounds;
use crate::env::Env;
use crate::journal::{ALONE, Change, Journal, Slot, Step};
use crate::{EventSink, Options, Reply, Request};

const IDENTITY_KEY: &str = "core.identity";
const DEVICE_PREFS_KEY: &str = "prefs.device";

/// Who this installation is: generated on the first start and kept with the data.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Identity {
    user: UserId,
    device: Id,
    library: DocId,
    private: DocId,
}

/// The preferences that belong to the device (`device_kv`), not to the person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct DevicePrefs {
    language: Language,
    finger_mode: FingerMode,
    pen_helper: PenHelper,
    pen_seen: bool,
    reader: ReadingRoute,
    typeset_view: TypesetView,
    export_format: ExportFormat,
}

impl DevicePrefs {
    /// The device's part of `prefs`.
    fn of(prefs: &Prefs) -> DevicePrefs {
        DevicePrefs {
            language: prefs.language,
            finger_mode: prefs.finger_mode,
            pen_helper: prefs.pen_helper,
            pen_seen: prefs.pen_seen,
            reader: prefs.reader,
            typeset_view: prefs.typeset_view,
            export_format: prefs.export_format,
        }
    }

    /// Overlays the device's part on `prefs`.
    fn overlay(self, prefs: &mut Prefs) {
        prefs.language = self.language;
        prefs.finger_mode = self.finger_mode;
        prefs.pen_helper = self.pen_helper;
        prefs.pen_seen = self.pen_seen;
        prefs.reader = self.reader;
        prefs.typeset_view = self.typeset_view;
        prefs.export_format = self.export_format;
    }
}

/// A main replica in memory.
struct Loaded {
    doc: LoroDoc,
    /// When it was last used, for evicting pages.
    used: u64,
    /// Pages: the box of each stroke's points, so a summary never decodes a stroke twice.
    bounds: HashMap<StrokeId, Bounds>,
}

/// An editing session: one window.
struct Session {
    /// Its Loro peer in every document it edits; random, never stored.
    peer: u64,
    journal: Journal,
    /// Its copy of each document it wrote to.
    replicas: HashMap<DocId, LoroDoc>,
    /// The window that opened it, so the shell can close everything a window left behind.
    owner: Option<String>,
}

struct Sub {
    id: u32,
    topics: HashSet<Topic>,
    owner: Option<String>,
    sink: EventSink,
}

/// What the commands since [`Engine::begin`] did and how to take it back.
#[derive(Default)]
struct Batch {
    writes: Vec<Write>,
    /// Documents changed in memory: dropped from memory if the save fails.
    touched: HashSet<DocId>,
    /// Documents whose summary row is written at the end.
    summaries: BTreeSet<DocId>,
    /// Journals as they were before the group, for every session a command changed.
    journals: HashMap<SessionId, Journal>,
    opened: Vec<SessionId>,
    closed: Vec<(SessionId, Session)>,
    device_prefs: Option<DevicePrefs>,
    events: Vec<Event>,
    compact: BTreeSet<DocId>,
    /// Give free pages back to the file system after the save (a quiet moment).
    tidy: bool,
    /// Counts changes to memory, so `exec` can tell a command that failed half-way.
    mutations: u64,
    /// A command failed after it had changed memory: the whole group is taken back.
    failed: Option<ApiError>,
}

/// The writes of one journalled command, made on the session's replicas.
pub(crate) struct Txn {
    session: SessionId,
    peer: u64,
    /// The unit new changes join (`journal::Change::unit`).
    unit: u32,
    /// The highest unit number handed out so far.
    units: u32,
    changes: Vec<Change>,
    index: HashMap<Slot, usize>,
    docs: Vec<DocId>,
    created: HashMap<DocId, (DocKind, Option<DocId>)>,
}

impl Txn {
    /// Starts a unit: the writes up to [`Txn::end_unit`] carry one stroke from one place to
    /// another, or take one stroke away, and undo takes them back as a whole or not at all.
    pub(crate) fn begin_unit(&mut self) {
        self.units += 1;
        self.unit = self.units;
    }

    /// Ends the unit; later writes stand for themselves again.
    pub(crate) fn end_unit(&mut self) {
        self.unit = ALONE;
    }
}

pub(crate) struct Engine {
    backing: Box<dyn Backing>,
    env: Arc<dyn Env>,
    opts: Options,
    ids: IdGenerator,
    user: UserId,
    device: Id,
    library: DocId,
    private: DocId,
    device_prefs: DevicePrefs,
    catalogue: HashMap<DocId, DocMeta>,
    /// What the search index holds for each document, as last saved.
    index: HashMap<DocId, IndexDoc>,
    /// Documents the index has not caught up with, and whether they changed (otherwise only
    /// the PDF text they show); the same as on disk.
    unindexed: HashMap<DocId, bool>,
    /// The document being indexed in parts, and the line its next part starts at, of how many.
    index_part: Option<(IndexDoc, u32, u32)>,
    /// Slices of background indexing in a row whose save failed.
    index_failures: u32,
    docs: HashMap<DocId, Loaded>,
    /// Courses whose leftovers were cleared and whose due trash was purged in this run.
    swept: HashSet<DocId>,
    sessions: HashMap<SessionId, Session>,
    subs: Vec<Sub>,
    next_sub: u32,
    batch: Batch,
    tick: u64,
    save_failed: bool,
    /// Documents saved since the sync client last asked (`engine/sync.rs`).
    changed: BTreeSet<DocId>,
    /// The library and the courses whose lists were not yet looked through for documents
    /// this device does not hold (`engine/sync.rs`, `scan_for_missing`): all of them at the
    /// start, and each again after an import changed it.
    unscanned: BTreeSet<DocId>,
    /// Told after a group saved documents (`engine/sync.rs`).
    changed_hook: Option<Box<dyn Fn() + Send>>,
    /// Courses whose `backgrounds` were not read since the start or since they were last
    /// saved, and the blobs each course names (`engine/sync.rs`, `scan_for_blobs`).
    blob_unscanned: BTreeSet<DocId>,
    blob_refs: HashMap<DocId, Vec<Hash>>,
    /// Blobs this device lacks and its home server was asked for: `true` when the server
    /// said it does not have the blob either (`blob_read` words its error by it).
    blob_waits: HashMap<Hash, bool>,
    /// The version of documents as they are stored, for those the engine knows it of (noted
    /// by the storage, or worked out since the start): what the sync connection is answered
    /// without loading the document (`engine/sync.rs`).
    versions: HashMap<DocId, VersionVector>,
    /// Documents whose entry in `versions` the storage has not noted yet.
    unnoted: BTreeSet<DocId>,
    /// The blocks of pages as they were made last (`engine/typeset.rs`). Not in [`Loaded`]: a
    /// lecture of more pages than stay in memory keeps its blocks.
    made: typeset::Made,
    /// The page each session reads, from `position.set`.
    reading: HashMap<SessionId, DocId>,
    /// Files the app's native side granted (`pdf.rs`).
    grants: pdf::Grants,
    /// The running export, the one kept in memory, and the save grants (`export.rs`).
    pub(crate) exports: export::Exports,
    /// Windows that wait for a system dialog, each under a number of its own
    /// ([`Engine::dialog_opened`]).
    dialogs: Vec<(u64, String)>,
    /// The next such number.
    #[cfg_attr(not(feature = "native"), allow(dead_code))]
    next_dialog: u64,
    /// What the engine keeps for the read loop (`reader.rs`).
    reader: reader::ReaderState,
}

/// Most pages one `position.set` folds (SP-LORO: a page of a lecture folds in about 9 ms on
/// R1, all 64 in memory in 565 ms); the next page switches fold the rest.
pub const FOLDS_PER_SWITCH: usize = 4;
/// Most sessions one owner (a window) holds; with one more, its oldest is closed.
pub const SESSIONS_MAX: usize = 16;
/// Most subscriptions one owner (a window) holds; with one more, its oldest ends.
pub const SUBSCRIPTIONS_MAX: usize = 64;
/// Most topics of one subscription: the editor names one per page of a lecture.
pub const TOPICS_MAX: usize = 4096;

pub(crate) fn fail(code: ErrorCode, key: &str) -> ApiError {
    ApiError::new(code).with_key(key)
}

/// An unexpected failure inside the core. The text names keys and ids, never note content.
pub(crate) fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal).with_param("reason", e.to_string())
}

/// The answer of an operation whose handler is not built yet: `not_implemented` with the
/// operation's name. The contract (`paigares_model::ops`) already holds it, so the UI can be
/// built against it.
pub(crate) fn not_built(command: &str) -> ApiError {
    fail(ErrorCode::NotImplemented, "error.not_implemented").with_param("command", command)
}

fn storage(e: BackingError) -> ApiError {
    match e {
        BackingError::Full(_) => ApiError::new(ErrorCode::StorageFull),
        BackingError::Unsupported => fail(ErrorCode::NotImplemented, "error.not_implemented"),
        BackingError::Other(m) => internal(m),
    }
}

pub(crate) fn json<T: Serialize>(value: &T) -> Result<Reply, ApiError> {
    serde_json::to_value(value)
        .map(Reply::Json)
        .map_err(internal)
}

fn is_ink_map(map: &str) -> bool {
    matches!(
        map,
        page::INK | page::INK_AUTHOR | page::INK_XF | page::INK_STYLE
    )
}

impl Engine {
    /// Opens the core on its storage. On the first start it creates the person's library and
    /// private document; on every start it clears what an undone creation left behind and
    /// purges courses whose 30 days in the trash are over.
    pub fn open(
        mut backing: Box<dyn Backing>,
        env: Arc<dyn Env>,
        opts: Options,
    ) -> Result<Engine, ApiError> {
        let rows = backing.catalogue().map_err(storage)?;
        let identity: Option<Identity> = backing
            .kv_get(IDENTITY_KEY)
            .map_err(storage)?
            .map(|b| serde_json::from_slice(&b).map_err(internal))
            .transpose()?;
        let device_prefs = backing
            .kv_get(DEVICE_PREFS_KEY)
            .map_err(storage)?
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut engine = Engine {
            backing,
            env,
            opts,
            ids: IdGenerator::new(),
            user: UserId::default(),
            device: Id::NIL,
            library: DocId::default(),
            private: DocId::default(),
            device_prefs,
            catalogue: rows.into_iter().map(|m| (m.id, m)).collect(),
            index: HashMap::new(),
            unindexed: HashMap::new(),
            index_part: None,
            index_failures: 0,
            docs: HashMap::new(),
            swept: HashSet::new(),
            sessions: HashMap::new(),
            subs: Vec::new(),
            next_sub: 1,
            batch: Batch::default(),
            tick: 0,
            save_failed: false,
            changed: BTreeSet::new(),
            unscanned: BTreeSet::new(),
            changed_hook: None,
            blob_unscanned: BTreeSet::new(),
            blob_refs: HashMap::new(),
            blob_waits: HashMap::new(),
            versions: HashMap::new(),
            unnoted: BTreeSet::new(),
            made: typeset::Made::default(),
            reading: HashMap::new(),
            grants: pdf::Grants::new(),
            exports: export::Exports::default(),
            dialogs: Vec::new(),
            next_dialog: 0,
            reader: reader::ReaderState::default(),
        };
        match identity {
            Some(i) => {
                (engine.user, engine.device) = (i.user, i.device);
                (engine.library, engine.private) = (i.library, i.private);
            }
            None => engine.first_start()?,
        }
        engine.read_versions()?;
        engine.unscanned = engine
            .catalogue
            .values()
            .filter(|m| matches!(m.kind, DocKind::Library | DocKind::Notebook))
            .map(|m| m.id)
            .collect();
        engine.blob_unscanned = engine
            .catalogue
            .values()
            .filter(|m| m.kind == DocKind::Notebook)
            .map(|m| m.id)
            .collect();
        // Both documents must load and pass their checks, or the core does not start.
        engine.doc(engine.library)?;
        engine.doc(engine.private)?;
        // The index as saved; what waits is indexed at quiet moments, never here.
        let state = engine.backing.search_state().map_err(storage)?;
        engine.index = state.docs.into_iter().map(|d| (d.owner, d)).collect();
        engine.unindexed = state.dirty.into_iter().collect();
        // Housekeeping; if it cannot be saved now it runs again at the next start.
        engine.begin();
        if let Err(e) = engine.sweep_library() {
            engine.batch.failed = Some(e);
        }
        let _ = engine.end();
        Ok(engine)
    }

    fn new_id(&mut self) -> Id {
        let mut random = [0u8; 10];
        self.env.random(&mut random);
        self.ids.next(self.env.now_ms(), random)
    }

    fn first_start(&mut self) -> Result<(), ApiError> {
        let now = self.env.now_ms();
        let identity = Identity {
            user: UserId(self.new_id()),
            device: self.new_id(),
            library: DocId(self.new_id()),
            private: DocId(self.new_id()),
        };
        let lib = library::new_library(identity.user, now).map_err(internal)?;
        let private = private::new_private(identity.user, now).map_err(internal)?;
        let mut writes = Vec::new();
        for (id, kind, doc) in [
            (identity.library, DocKind::Library, &lib),
            (identity.private, DocKind::Private, &private),
        ] {
            ensure_peer(doc, identity.user, identity.device).map_err(internal)?;
            doc.commit();
            let data = doc.export(ExportMode::all_updates()).map_err(internal)?;
            writes.push(Write::Create {
                doc: id,
                kind,
                parent: None,
                at: now,
            });
            writes.push(Write::Append {
                doc: id,
                data,
                peer: doc.peer_id(),
                at: now,
            });
        }
        writes.push(Write::KvPut {
            key: IDENTITY_KEY.to_owned(),
            value: serde_json::to_vec(&identity).map_err(internal)?,
        });
        self.save(writes, &HashSet::new()).map_err(storage)?;
        self.catalogue = self
            .backing
            .catalogue()
            .map_err(storage)?
            .into_iter()
            .map(|m| (m.id, m))
            .collect();
        (self.user, self.device) = (identity.user, identity.device);
        (self.library, self.private) = (identity.library, identity.private);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Groups
    // -----------------------------------------------------------------------------------------

    /// Starts a group of commands.
    pub fn begin(&mut self) {
        self.batch = Batch::default();
    }

    /// Runs one command or query of the group. Its answer may be handed out only after
    /// [`Engine::end`] succeeded.
    /// Runs `body` as one command of the group, outside the call list (the parts of
    /// `pdf.import`): a failure after a change in memory takes the group back, as in `exec`.
    pub(crate) fn exec_with<T>(
        &mut self,
        name: &str,
        body: impl FnOnce(&mut Engine) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        if let Some(e) = &self.batch.failed {
            return Err(e.clone());
        }
        let mark = self.batch.mutations;
        let result = body(self);
        if let Err(e) = &result
            && mark != self.batch.mutations
        {
            self.batch.failed = Some(internal(format!("{name} failed half-way: {e}")));
        }
        result
    }

    /// The blob store as a handle for workers.
    pub(crate) fn blob_sink(&mut self) -> Option<Arc<dyn crate::backing::BlobSink>> {
        self.backing.blob_sink()
    }

    pub fn exec(&mut self, request: &Request) -> Result<Reply, ApiError> {
        if let Some(e) = &self.batch.failed {
            return Err(e.clone());
        }
        // An ink batch stays under the size limit of an update batch (4 MiB).
        let limit = paigares_model::capabilities::Limits::default().update_batch as usize;
        if request.payload.len() > limit {
            return Err(ApiError::new(ErrorCode::PayloadTooLarge)
                .with_key("error.batch_invalid")
                .with_param("reason", "too_large")
                .with_param("offset", limit));
        }
        let call = Call::decode(&request.name, &request.args)
            .map_err(|e| e.into_api_error(&request.name))?;
        let mark = self.batch.mutations;
        let result = self.dispatch(call, &request.payload, request.owner.as_deref());
        if let Err(e) = &result
            && mark != self.batch.mutations
        {
            // The command changed memory before it failed. Rather than guess what to keep, the
            // whole group is taken back and read again from the backing.
            self.batch.failed = Some(internal(format!("{} failed half-way: {e}", request.name)));
        }
        result
    }

    /// Whether the group changed anything since [`Engine::begin`], so that the search index on
    /// disk may be behind the documents in memory until [`Engine::end`].
    pub fn unsaved(&self) -> bool {
        self.batch.mutations > 0 || !self.batch.writes.is_empty()
    }

    /// Saves the group. `Ok`: every change is durable and the events are out. `Err`: nothing
    /// of the group happened; every command of it must answer this error.
    pub fn end(&mut self) -> Result<(), ApiError> {
        let mut batch = std::mem::take(&mut self.batch);
        if let Some(e) = batch.failed.take() {
            self.rollback(batch);
            return Err(e);
        }
        for doc in &batch.summaries {
            if let Some(m) = self.catalogue.get(doc) {
                batch.writes.push(Write::Summary {
                    doc: *doc,
                    rev: m.rev,
                    strokes: m.strokes,
                    ink_bottom: m.ink_bottom,
                    updated: m.updated,
                });
            }
        }
        let saved: Vec<DocId> = batch
            .writes
            .iter()
            .filter_map(|w| match w {
                // A deleted document counts too: the sync client lets go of it.
                Write::Append { doc, .. } | Write::Delete { doc } => Some(*doc),
                _ => None,
            })
            .collect();
        self.note_versions(&saved, &mut batch.writes);
        let mut touched: Vec<DocId> = batch.touched.iter().copied().collect();
        touched.sort_unstable();
        let checked = self.index_changes(&touched, &mut batch.writes);
        if let Err(e) = self.save(std::mem::take(&mut batch.writes), &checked) {
            self.rollback(batch);
            return Err(storage(e));
        }
        let news = !saved.is_empty();
        // A course that was saved may name other blobs now; one that was deleted names none.
        for doc in &saved {
            match self.catalogue.get(doc).map(|m| m.kind) {
                Some(DocKind::Notebook) => {
                    self.blob_unscanned.insert(*doc);
                }
                Some(_) => {}
                None => {
                    self.blob_refs.remove(doc);
                }
            }
        }
        self.changed.extend(saved);
        if news && let Some(hook) = &self.changed_hook {
            hook();
        }
        let compact = std::mem::take(&mut batch.compact);
        let mut events = std::mem::take(&mut batch.events);
        self.compact(compact, &mut events);
        self.evict(&mut events);
        if batch.tidy {
            // Housekeeping: a failure only leaves the file larger until the next time.
            let _ = self.backing.tidy();
        }
        self.deliver(&events);
        Ok(())
    }

    /// Takes a failed group back: memory returns to what the backing holds.
    fn rollback(&mut self, batch: Batch) {
        for doc in &batch.touched {
            self.docs.remove(doc);
            // What the group wrote never happened, and its version numbers are given again.
            self.made.forget(*doc);
            for s in self.sessions.values_mut() {
                s.replicas.remove(doc);
            }
        }
        for (id, journal) in batch.journals {
            if let Some(s) = self.sessions.get_mut(&id) {
                s.journal = journal;
            }
        }
        for id in batch.opened {
            self.sessions.remove(&id);
        }
        for (id, session) in batch.closed {
            self.sessions.insert(id, session);
        }
        if let Some(p) = batch.device_prefs {
            self.device_prefs = p;
        }
        if let Ok(rows) = self.backing.catalogue() {
            self.catalogue = rows.into_iter().map(|m| (m.id, m)).collect();
        }
    }

    /// Replaces long update tails by one blob (plan: after 500 updates or 1 MiB, and when a
    /// page leaves memory). Runs after the group is saved, so it never delays an answer; a
    /// failure is reported as an event and tried again after the document's next change.
    ///
    /// The blob is the whole history without the state (`all_updates`), not a Loro snapshot:
    /// SP-LORO measured 5.6 B per point at rest for it against 9.6 for snapshots, which carry
    /// every stroke twice, with the same time to open (ADR-0006).
    fn compact(&mut self, docs: BTreeSet<DocId>, events: &mut Vec<Event>) {
        for id in docs {
            let Some(loaded) = self.docs.get(&id) else {
                continue;
            };
            let result = loaded
                .doc
                .export(ExportMode::all_updates())
                .map_err(internal)
                .and_then(|snapshot| self.backing.compact(id, &snapshot).map_err(storage));
            match result {
                Ok(()) => {
                    if let Some(m) = self.catalogue.get_mut(&id) {
                        (m.tail_n, m.tail_bytes) = (0, 0);
                    }
                    if std::mem::take(&mut self.save_failed) {
                        events.push(Event::Saved);
                    }
                }
                Err(error) => {
                    if !std::mem::replace(&mut self.save_failed, true) {
                        events.push(Event::SaveFailed { error });
                    }
                }
            }
        }
    }

    /// Keeps at most `max_loaded_pages` pages in memory; the least recently used go first,
    /// their update tail folded into one blob. The page a window is on stays: imports of the
    /// sync connection use many pages in a row, and the page being written would otherwise
    /// leave memory under the pen and be loaded again by the next stroke.
    fn evict(&mut self, events: &mut Vec<Event>) {
        let open: HashSet<DocId> = self
            .reading
            .iter()
            .filter(|(session, _)| self.sessions.contains_key(session))
            .map(|(_, page)| *page)
            .collect();
        let mut pages: Vec<(u64, DocId)> = self
            .docs
            .iter()
            .filter(|(id, _)| {
                self.catalogue
                    .get(id)
                    .is_some_and(|m| m.kind == DocKind::Page)
            })
            .map(|(id, l)| (l.used, *id))
            .collect();
        if pages.len() <= self.opts.max_loaded_pages {
            return;
        }
        pages.sort_unstable();
        let excess = pages.len() - self.opts.max_loaded_pages;
        let gone: Vec<DocId> = pages
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| !open.contains(id))
            .take(excess)
            .collect();
        let tails: BTreeSet<DocId> = gone
            .iter()
            .copied()
            .filter(|id| self.catalogue.get(id).is_some_and(|m| m.tail_n > 1))
            .collect();
        self.compact(tails, events);
        for id in gone {
            self.unload(id);
        }
    }

    /// Takes a document out of memory whose main replica is what the storage holds, and
    /// keeps its version for the sync connection.
    fn unload(&mut self, id: DocId) {
        if let Some(loaded) = self.docs.remove(&id)
            && self.catalogue.contains_key(&id)
            && !self.versions.contains_key(&id)
        {
            self.versions.insert(id, loaded.doc.oplog_vv());
            self.unnoted.insert(id);
        }
        for s in self.sessions.values_mut() {
            s.replicas.remove(&id);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Documents
    // -----------------------------------------------------------------------------------------

    /// The main replica of a document, loaded and checked on first use.
    pub(crate) fn doc(&mut self, id: DocId) -> Result<LoroDoc, ApiError> {
        self.tick += 1;
        if let Some(l) = self.docs.get_mut(&id) {
            l.used = self.tick;
            return Ok(l.doc.clone());
        }
        let doc = self.load_checked(id)?;
        self.docs.insert(
            id,
            Loaded {
                doc: doc.clone(),
                used: self.tick,
                bounds: HashMap::new(),
            },
        );
        Ok(doc)
    }

    /// Reads a document from the backing and checks it, without keeping it in memory.
    pub(super) fn load_checked(&mut self, id: DocId) -> Result<LoroDoc, ApiError> {
        let kind = self
            .catalogue
            .get(&id)
            .map(|m| m.kind)
            .ok_or_else(|| internal(format!("document {id} is not in the catalogue")))?;
        let stored = self
            .backing
            .load(id)
            .map_err(storage)?
            .ok_or_else(|| internal(format!("document {id} has no data")))?;
        let doc = LoroDoc::new();
        if let Some(snapshot) = &stored.snapshot {
            doc.import(snapshot).map_err(internal)?;
        }
        if !stored.updates.is_empty() {
            let status = doc.import_batch(&stored.updates).map_err(internal)?;
            if status.pending.is_some() {
                return Err(internal(format!("document {id} misses updates")));
            }
        }
        check_doc(&doc, Some(kind)).map_err(|e| internal(format!("document {id}: {e}")))?;
        self.check_version(id, &doc);
        Ok(doc)
    }

    pub(crate) fn library(&mut self) -> Result<LoroDoc, ApiError> {
        self.doc(self.library)
    }

    /// A course's document. On its first use in a run, pages left behind by an undone creation
    /// are deleted and items whose 30 days in the trash are over are purged.
    pub(crate) fn notebook(&mut self, course: DocId) -> Result<LoroDoc, ApiError> {
        let doc = self.doc(course)?;
        if self.swept.insert(course) {
            // The sweep is complete in itself: if the command that happened to load the course
            // fails later for its own reasons, the sweep still stands.
            let mark = self.batch.mutations;
            self.sweep_course(course, &doc)?;
            self.batch.mutations = mark;
        }
        Ok(doc)
    }

    /// The page's summary from its main replica: strokes and the lowest ink point.
    fn summarize(&mut self, page_id: DocId) -> Result<(u32, f32), ApiError> {
        let doc = self.doc(page_id)?;
        let ink = paigares_doc::value::map_entries(&doc, page::INK);
        let Some(loaded) = self.docs.get_mut(&page_id) else {
            return Ok((0, 0.0));
        };
        let mut bottom = 0f32;
        let mut seen = HashSet::with_capacity(ink.len());
        for (key, value) in &ink {
            let Some(id) = paigares_doc::value::parse_id_key(key).map(StrokeId) else {
                continue;
            };
            seen.insert(id);
            let raw = match loaded.bounds.get(&id) {
                Some(b) => Some(*b),
                None => {
                    let b = paigares_doc::value::as_bytes(value).and_then(Bounds::of_stroke);
                    if let Some(b) = b {
                        loaded.bounds.insert(id, b);
                    }
                    b
                }
            };
            if let Some(b) = raw {
                let xf = map_get(&doc, page::INK_XF, key).and_then(|v| page::decode_xf(&v));
                bottom = bottom.max(b.transformed(xf).max_y);
            }
        }
        loaded.bounds.retain(|id, _| seen.contains(id));
        Ok((ink.len() as u32, bottom))
    }

    /// Notes that `data` was applied to the main replica of `doc` and must be saved.
    fn appended(&mut self, doc: DocId, data: Vec<u8>, peer: u64, now: u64) {
        if let Some(m) = self.catalogue.get_mut(&doc) {
            m.tail_n += 1;
            m.tail_bytes += data.len() as u64;
            m.updated = now;
            if m.tail_n >= self.opts.snapshot_updates || m.tail_bytes >= self.opts.snapshot_bytes {
                self.batch.compact.insert(doc);
            }
        }
        self.batch.touched.insert(doc);
        self.batch.mutations += 1;
        self.batch.summaries.insert(doc);
        self.batch.writes.push(Write::Append {
            doc,
            data,
            peer,
            at: now,
        });
    }

    /// Raises a page's change counter and refreshes its summary after its ink changed.
    fn bump_page(&mut self, page_id: DocId) -> Result<(), ApiError> {
        let (strokes, ink_bottom) = self.summarize(page_id)?;
        if let Some(m) = self.catalogue.get_mut(&page_id) {
            m.rev += 1;
            m.strokes = strokes;
            m.ink_bottom = ink_bottom;
        }
        self.batch.summaries.insert(page_id);
        Ok(())
    }

    /// Changes a main replica directly, outside any journal (preferences, reading positions,
    /// purging). Returns whether anything changed.
    pub(crate) fn direct(
        &mut self,
        id: DocId,
        edit: impl FnOnce(&LoroDoc) -> Result<(), paigares_doc::DocError>,
    ) -> Result<bool, ApiError> {
        let doc = self.doc(id)?;
        let from = doc.oplog_vv();
        // From here on a failure leaves the replica half-changed; counting it makes `exec` take
        // the group back.
        self.batch.touched.insert(id);
        self.batch.mutations += 1;
        edit(&doc).map_err(internal)?;
        doc.commit();
        if doc.oplog_vv() == from {
            return Ok(false);
        }
        ensure_peer(&doc, self.user, self.device).map_err(internal)?;
        doc.commit();
        let data = doc.export(ExportMode::updates(&from)).map_err(internal)?;
        let now = self.env.now_ms();
        self.appended(id, data, doc.peer_id(), now);
        Ok(true)
    }

    /// Deletes a document for good.
    fn delete_doc(&mut self, id: DocId) {
        self.catalogue.remove(&id);
        self.docs.remove(&id);
        self.made.forget(id);
        for s in self.sessions.values_mut() {
            s.replicas.remove(&id);
        }
        self.batch.touched.insert(id);
        self.batch.mutations += 1;
        self.batch.summaries.remove(&id);
        self.batch.compact.remove(&id);
        self.batch.writes.push(Write::Delete { doc: id });
    }

    // -----------------------------------------------------------------------------------------
    // Sessions and transactions
    // -----------------------------------------------------------------------------------------

    fn session(&self, id: SessionId) -> Result<&Session, ApiError> {
        self.sessions
            .get(&id)
            .ok_or_else(|| fail(ErrorCode::NotFound, "error.session_unknown"))
    }

    pub(crate) fn undo_state(&self, id: SessionId) -> UndoState {
        self.sessions
            .get(&id)
            .map(|s| s.journal.state())
            .unwrap_or_default()
    }

    /// The session's journal, for changing; the group remembers how it was.
    fn journal_mut(&mut self, id: SessionId) -> Result<&mut Journal, ApiError> {
        let s = self
            .sessions
            .get_mut(&id)
            .ok_or_else(|| fail(ErrorCode::NotFound, "error.session_unknown"))?;
        self.batch
            .journals
            .entry(id)
            .or_insert_with(|| s.journal.clone());
        Ok(&mut s.journal)
    }

    /// Starts the writes of one journalled command of `session`.
    pub(crate) fn txn(&mut self, session: SessionId) -> Result<Txn, ApiError> {
        let peer = self.session(session)?.peer;
        Ok(Txn {
            session,
            peer,
            unit: ALONE,
            units: ALONE,
            changes: Vec::new(),
            index: HashMap::new(),
            docs: Vec::new(),
            created: HashMap::new(),
        })
    }

    /// The session's replica of `doc`, brought up to the main replica on its first use in this
    /// transaction.
    fn replica(&mut self, txn: &mut Txn, doc: DocId) -> Result<LoroDoc, ApiError> {
        if !txn.docs.contains(&doc) {
            let main = self.doc(doc)?;
            let session = self
                .sessions
                .get_mut(&txn.session)
                .ok_or_else(|| fail(ErrorCode::NotFound, "error.session_unknown"))?;
            match session.replicas.get(&doc) {
                Some(r) => {
                    let have = r.oplog_vv();
                    if have != main.oplog_vv() {
                        let news = main.export(ExportMode::updates(&have)).map_err(internal)?;
                        r.import(&news).map_err(internal)?;
                    }
                }
                None => {
                    let r = main.fork();
                    r.set_peer_id(txn.peer).map_err(internal)?;
                    session.replicas.insert(doc, r);
                }
            }
            txn.docs.push(doc);
        }
        self.sessions
            .get(&txn.session)
            .and_then(|s| s.replicas.get(&doc))
            .cloned()
            .ok_or_else(|| internal("the session replica is gone"))
    }

    /// What the transaction sees of `doc`: its own replica where it wrote, else the main one.
    pub(crate) fn view(&mut self, txn: &Txn, doc: DocId) -> Result<LoroDoc, ApiError> {
        if txn.docs.contains(&doc)
            && let Some(r) = self
                .sessions
                .get(&txn.session)
                .and_then(|s| s.replicas.get(&doc))
        {
            return Ok(r.clone());
        }
        self.doc(doc)
    }

    /// Writes one slot on the session's replica and notes the change. Writing the value the
    /// slot already holds does nothing.
    pub(crate) fn set(
        &mut self,
        txn: &mut Txn,
        slot: Slot,
        value: Option<LoroValue>,
    ) -> Result<(), ApiError> {
        let replica = self.replica(txn, slot.doc)?;
        let current = map_get(&replica, slot.map, &slot.key);
        if current == value {
            return Ok(());
        }
        map_set(&replica, slot.map, &slot.key, value.as_ref()).map_err(internal)?;
        match txn.index.get(&slot) {
            Some(&i) => {
                txn.changes[i].after = value;
                if txn.unit != ALONE {
                    txn.changes[i].unit = txn.unit;
                }
            }
            None => {
                txn.index.insert(slot.clone(), txn.changes.len());
                txn.changes.push(Change {
                    slot,
                    before: current,
                    after: value,
                    unit: txn.unit,
                });
            }
        }
        Ok(())
    }

    /// Adds a new document, created by the session under its peer (`txn.peer`), to the
    /// transaction.
    pub(crate) fn create(
        &mut self,
        txn: &mut Txn,
        id: DocId,
        kind: DocKind,
        parent: Option<DocId>,
        doc: LoroDoc,
    ) -> Result<(), ApiError> {
        debug_assert_eq!(
            doc.peer_id(),
            txn.peer,
            "a session writes under its own peer"
        );
        let session = self
            .sessions
            .get_mut(&txn.session)
            .ok_or_else(|| fail(ErrorCode::NotFound, "error.session_unknown"))?;
        session.replicas.insert(id, doc);
        txn.docs.push(id);
        txn.created.insert(id, (kind, parent));
        Ok(())
    }

    /// Drops what a transaction wrote; the main replicas never saw it.
    pub(crate) fn abort(&mut self, txn: Txn) {
        if let Some(s) = self.sessions.get_mut(&txn.session) {
            for doc in &txn.docs {
                s.replicas.remove(doc);
            }
        }
    }

    /// Commits the transaction: one commit per session replica, imported into the main
    /// replicas and queued for the backing. Answers what changed.
    pub(crate) fn finish(&mut self, txn: Txn) -> Result<Vec<Change>, ApiError> {
        let changes: Vec<Change> = txn
            .changes
            .into_iter()
            .filter(|c| c.before != c.after)
            .collect();
        let now = self.env.now_ms();
        // From here on the replicas and the main documents may differ until the end; if anything
        // fails, the group is taken back and all of them are read again.
        self.batch.mutations += 1;
        self.batch.touched.extend(txn.docs.iter().copied());
        for doc in &txn.docs {
            let replica = self
                .sessions
                .get(&txn.session)
                .and_then(|s| s.replicas.get(doc))
                .cloned()
                .ok_or_else(|| internal("the session replica is gone"))?;
            let created = txn.created.get(doc).copied();
            if created.is_some() || changes.iter().any(|c| c.slot.doc == *doc) {
                ensure_peer(&replica, self.user, self.device).map_err(internal)?;
            }
            replica.commit();
            let (main, from) = match created {
                Some((kind, parent)) => {
                    let main = LoroDoc::new();
                    self.tick += 1;
                    self.catalogue.insert(
                        *doc,
                        DocMeta {
                            id: *doc,
                            kind,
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
                        *doc,
                        Loaded {
                            doc: main.clone(),
                            used: self.tick,
                            bounds: HashMap::new(),
                        },
                    );
                    self.batch.touched.insert(*doc);
                    self.batch.writes.push(Write::Create {
                        doc: *doc,
                        kind,
                        parent,
                        at: now,
                    });
                    (main, VersionVector::default())
                }
                None => {
                    let main = self.doc(*doc)?;
                    let from = main.oplog_vv();
                    (main, from)
                }
            };
            if replica.oplog_vv() == from {
                continue;
            }
            let data = replica
                .export(ExportMode::updates(&from))
                .map_err(internal)?;
            self.batch.touched.insert(*doc);
            main.import(&data).map_err(internal)?;
            self.appended(*doc, data, txn.peer, now);
        }
        let mut pages: Vec<DocId> = Vec::new();
        for c in changes.iter().filter(|c| is_ink_map(c.slot.map)) {
            if !pages.contains(&c.slot.doc) {
                pages.push(c.slot.doc);
            }
        }
        for p in pages {
            self.bump_page(p)?;
        }
        Ok(changes)
    }

    /// Finishes a journalled command: commits, adds the step to the session's journal (unless
    /// nothing changed) and queues the events. Answers the step's changes.
    pub(crate) fn commit_step(
        &mut self,
        txn: Txn,
    ) -> Result<(Vec<Change>, Vec<InkDelta>), ApiError> {
        let session = txn.session;
        let changes = self.finish(txn)?;
        if changes.is_empty() {
            return Ok((changes, Vec::new()));
        }
        self.journal_mut(session)?.push(Step::new(changes.clone()));
        let deltas = self.announce(Some(session), &changes)?;
        let undo = self.undo_state(session);
        self.emit(Event::UndoChanged { session, undo });
        Ok((changes, deltas))
    }

    /// Runs the writes of one journalled command; an error drops them.
    pub(crate) fn step(
        &mut self,
        session: SessionId,
        body: impl FnOnce(&mut Engine, &mut Txn) -> Result<(), ApiError>,
    ) -> Result<(Vec<Change>, Vec<InkDelta>), ApiError> {
        let mut txn = self.txn(session)?;
        if let Err(e) = body(self, &mut txn) {
            self.abort(txn);
            return Err(e);
        }
        self.commit_step(txn)
    }

    // -----------------------------------------------------------------------------------------
    // Events
    // -----------------------------------------------------------------------------------------

    pub(crate) fn emit(&mut self, event: Event) {
        // The latest undo state of a session replaces an earlier one of the same group.
        if let Event::UndoChanged { session, .. } = &event {
            self.batch
                .events
                .retain(|e| !matches!(e, Event::UndoChanged { session: s, .. } if s == session));
        }
        if !self.batch.events.contains(&event) {
            self.batch.events.push(event);
        }
    }

    /// The ink that changed, per page, after the changes reached the main replicas.
    pub(crate) fn ink_deltas(&mut self, changes: &[Change]) -> Result<Vec<InkDelta>, ApiError> {
        // true: on the page now; false: gone.
        let mut pages: Vec<(DocId, Vec<(StrokeId, bool)>)> = Vec::new();
        for c in changes.iter().filter(|c| is_ink_map(c.slot.map)) {
            let Some(id) = paigares_doc::value::parse_id_key(&c.slot.key).map(StrokeId) else {
                continue;
            };
            let doc = self.doc(c.slot.doc)?;
            let present = page::has_stroke(&doc, id);
            // A transform or style without its stroke is a leftover nobody sees.
            if !present && c.slot.map != page::INK {
                continue;
            }
            let entry = match pages.iter_mut().find(|(p, _)| *p == c.slot.doc) {
                Some(e) => e,
                None => {
                    pages.push((c.slot.doc, Vec::new()));
                    pages.last_mut().ok_or_else(|| internal("no page"))?
                }
            };
            if !entry.1.iter().any(|(s, _)| *s == id) {
                entry.1.push((id, present));
            }
        }
        Ok(pages
            .into_iter()
            .map(|(page_id, strokes)| InkDelta {
                page: page_id,
                rev: self.catalogue.get(&page_id).map_or(0, |m| m.rev),
                upserted: strokes
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(s, _)| *s)
                    .collect(),
                removed: strokes
                    .iter()
                    .filter(|(_, on)| !*on)
                    .map(|(s, _)| *s)
                    .collect(),
            })
            .collect())
    }

    /// Queues the events of a set of changes: reload hints for the library, the course and the
    /// trash, and the ink deltas of each page.
    pub(crate) fn announce(
        &mut self,
        session: Option<SessionId>,
        changes: &[Change],
    ) -> Result<Vec<InkDelta>, ApiError> {
        for c in changes {
            let doc = c.slot.doc;
            let trash_map = c.slot.map == library::TRASH || c.slot.map == notebook::TRASH;
            if doc == self.library {
                self.emit(Event::LibraryChanged);
                if let Some(course) = paigares_doc::value::parse_id_key(&c.slot.key) {
                    self.emit(Event::CourseChanged {
                        course: DocId(course),
                        session,
                    });
                }
            } else if let Some(meta) = self.catalogue.get(&doc).copied() {
                let course = if meta.kind == DocKind::Page {
                    meta.parent.unwrap_or(doc)
                } else {
                    doc
                };
                self.emit(Event::LibraryChanged);
                self.emit(Event::CourseChanged { course, session });
            }
            if trash_map {
                self.emit(Event::TrashChanged);
            }
            if c.slot.map == page::READINGS || c.slot.map == page::CORRECTIONS {
                self.readings_changed(doc, session);
            }
        }
        self.tell_reader(session.is_some(), changes);
        let deltas = self.ink_deltas(changes)?;
        for delta in &deltas {
            self.emit(Event::InkChanged {
                session,
                delta: delta.clone(),
            });
        }
        Ok(deltas)
    }

    /// Tells the read loop which pages changed what it reads: their ink (a block's region hash
    /// follows from its strokes and their transforms) or their corrections (a `type`
    /// correction changes what a block is read as), and which pages got readings from
    /// elsewhere. Only queues notes.
    fn tell_reader(&mut self, local: bool, changes: &[Change]) {
        let mut inked: Vec<(DocId, Vec<StrokeId>)> = Vec::new();
        let mut read: Vec<DocId> = Vec::new();
        for c in changes {
            let page_id = c.slot.doc;
            if is_ink_map(c.slot.map) || c.slot.map == page::CORRECTIONS {
                let at = match inked.iter().position(|(p, _)| *p == page_id) {
                    Some(at) => at,
                    None => {
                        inked.push((page_id, Vec::new()));
                        inked.len() - 1
                    }
                };
                let stroke = paigares_doc::value::parse_id_key(&c.slot.key).map(StrokeId);
                if let Some(stroke) = stroke.filter(|_| is_ink_map(c.slot.map))
                    && !inked[at].1.contains(&stroke)
                {
                    inked[at].1.push(stroke);
                }
            } else if c.slot.map == page::READINGS && !read.contains(&page_id) {
                read.push(page_id);
            }
        }
        for (page_id, strokes) in inked {
            self.reader.note(reader::Note::Ink {
                page: page_id,
                local,
                strokes,
            });
        }
        for page_id in read {
            self.reader.note(reader::Note::Readings { page: page_id });
        }
    }

    /// Queues `readings_changed` for a page whose readings or corrections changed, on its
    /// course's topic. A page no course lists any more has nobody to tell.
    fn readings_changed(&mut self, page_id: DocId, session: Option<SessionId>) {
        let Some(course) = self
            .catalogue
            .get(&page_id)
            .filter(|m| m.kind == DocKind::Page)
            .and_then(|m| m.parent)
        else {
            return;
        };
        if !self.catalogue.contains_key(&course) {
            return;
        }
        // Best effort: the change is saved already, and a course that does not load now has
        // nobody to show it anyway.
        let Ok(nb) = self.doc(course) else {
            return;
        };
        if let Some(entry) = notebook::page(&nb, page_id) {
            self.emit(Event::ReadingsChanged {
                course,
                section: entry.section,
                page: page_id,
                session,
            });
        }
    }

    /// Whether the window `owner` (any, for `None`) listens to `topic`.
    pub(crate) fn listens(&self, owner: Option<&str>, topic: &Topic) -> bool {
        self.subs.iter().any(|s| {
            s.topics.contains(topic) && owner.is_none_or(|o| s.owner.as_deref() == Some(o))
        })
    }

    fn deliver(&self, events: &[Event]) {
        for event in events {
            let topic = event.topic();
            // A drop is told only to the window it landed on, which alone may use its token, and
            // so is a file dragged over it.
            let only = match event {
                Event::FileDropped { window, .. } | Event::FileHover { window, .. } => {
                    Some(window.as_str())
                }
                _ => None,
            };
            for sub in self.subs.iter().filter(|s| {
                s.topics.contains(&topic) && only.is_none_or(|w| s.owner.as_deref() == Some(w))
            }) {
                (sub.sink)(event);
            }
        }
    }

    /// Subscribes `sink` to the events of `topics`. A subscription names at most
    /// [`TOPICS_MAX`] topics, and an owner holds at most [`SUBSCRIPTIONS_MAX`] subscriptions:
    /// with one more, its oldest ends.
    pub fn subscribe(
        &mut self,
        topics: Vec<Topic>,
        owner: Option<String>,
        sink: EventSink,
    ) -> Result<u32, ApiError> {
        if topics.len() > TOPICS_MAX {
            return Err(fail(ErrorCode::PayloadTooLarge, "error.payload_too_large")
                .with_param("max", TOPICS_MAX));
        }
        if let Some(owner) = owner.as_deref() {
            let held = |s: &&Sub| s.owner.as_deref() == Some(owner);
            // `subs` is in the order of subscribing: the first of the owner is its oldest.
            while self.subs.iter().filter(held).count() >= SUBSCRIPTIONS_MAX {
                let Some(oldest) = self.subs.iter().position(|s| held(&s)) else {
                    break;
                };
                self.subs.remove(oldest);
            }
        }
        let id = self.next_sub;
        self.next_sub = self.next_sub.wrapping_add(1).max(1);
        self.subs.push(Sub {
            id,
            topics: topics.into_iter().collect(),
            owner,
            sink,
        });
        // The owner's oldest subscription may have gone for this one.
        self.export_unheard();
        Ok(id)
    }

    /// Ends a subscription; unknown ids are ignored.
    pub fn unsubscribe(&mut self, id: u32) {
        self.subs.retain(|s| s.id != id);
        self.export_unheard();
    }

    /// Closes every session, subscription and file grant of a window (it closed or reloaded).
    pub fn release(&mut self, owner: &str) {
        self.release_grants(owner);
        self.release_exports(owner);
        self.dialogs.retain(|(_, window)| window != owner);
        self.subs.retain(|s| s.owner.as_deref() != Some(owner));
        self.export_unheard();
        self.sessions
            .retain(|_, s| s.owner.as_deref() != Some(owner));
    }

    /// The window `owner` opens a system dialog, which may stay open a long while without the
    /// engine. Answers the number to ask [`Engine::dialog_closed`] with.
    #[cfg(feature = "native")]
    pub(crate) fn dialog_opened(&mut self, owner: &str) -> u64 {
        let dialog = self.next_dialog;
        self.next_dialog += 1;
        self.dialogs.push((dialog, owner.to_owned()));
        dialog
    }

    /// The dialog closed. Answers whether the page that opened it is still there: a window that
    /// closed or reloaded meanwhile was released already, so a grant given to it now would be
    /// one nobody asked for and nobody takes back.
    #[cfg(feature = "native")]
    pub(crate) fn dialog_closed(&mut self, dialog: u64) -> bool {
        let before = self.dialogs.len();
        self.dialogs.retain(|(d, _)| *d != dialog);
        self.dialogs.len() != before
    }

    // -----------------------------------------------------------------------------------------
    // Dispatch
    // -----------------------------------------------------------------------------------------

    fn dispatch(
        &mut self,
        call: Call,
        payload: &[u8],
        owner: Option<&str>,
    ) -> Result<Reply, ApiError> {
        match call {
            Call::SessionOpen(_) => json(&self.session_open(owner)),
            Call::SessionClose(a) => {
                if let Some(s) = self.sessions.remove(&a.session) {
                    self.batch.closed.push((a.session, s));
                }
                json(&())
            }
            Call::LibraryList(_) => json(&self.library_list()?),
            Call::CourseCreate(a) => json(&self.course_create(a)?),
            Call::CourseGet(a) => json(&self.course_get(a.course)?),
            Call::CourseRename(a) => json(&self.course_rename(a)?),
            Call::CourseSetPaper(a) => json(&self.course_set_paper(a)?),
            Call::CourseTrash(a) => json(&self.course_trash(a)?),
            Call::SectionCreate(a) => json(&self.section_create(a)?),
            Call::SectionTrash(a) => json(&self.section_trash(a)?),
            Call::PageList(a) => json(&self.page_list(a.course, a.section)?),
            Call::PageTrash(a) => json(&self.page_trash(a)?),
            Call::InkPage(a) => self.ink_page(a.page, None).map(|Binary(b)| Reply::Bytes(b)),
            Call::InkStrokes(a) => self
                .ink_page(a.page, Some(&a.ids))
                .map(|Binary(b)| Reply::Bytes(b)),
            Call::InkAdd(a) => json(&self.ink_add(a, payload)?),
            Call::InkErase(a) => json(&self.ink_erase(a, payload)?),
            Call::InkTransform(a) => json(&self.ink_transform(a)?),
            Call::InkRestyle(a) => json(&self.ink_restyle(a)?),
            Call::InkMoveToPage(a) => json(&self.ink_move_to_page(a)?),
            Call::Undo(a) => json(&self.undo_redo(a.session, true)?),
            Call::Redo(a) => json(&self.undo_redo(a.session, false)?),
            Call::PrefsGet(_) => json(&self.prefs()?),
            Call::PrefsSet(a) => json(&self.prefs_set(a)?),
            Call::PositionSet(a) => {
                self.position_set(a)?;
                json(&())
            }
            Call::PositionLast(_) => json(&self.position_last()?),
            Call::TrashList(_) => json(&self.trash_list()?),
            Call::TrashRestore(a) => json(&self.trash_restore(a)?),
            Call::TrashPurge(a) => json(&self.trash_purge(a)?),
            Call::TrashEmpty(a) => json(&self.trash_empty(a)?),
            // It takes a path, and a window never names one (ADR-0017): only the command line runs it.
            // A window will hand in a token of a folder dialog, as `pdf.choose` does.
            #[cfg(feature = "native")]
            Call::ImportV03(_) if owner.is_some() => Err(ApiError::new(ErrorCode::Forbidden)),
            #[cfg(feature = "native")]
            Call::ImportV03(a) => json(&self.import_v03(a)?),
            // The browser build reads no folders.
            #[cfg(not(feature = "native"))]
            Call::ImportV03(_) => Err(fail(ErrorCode::NotImplemented, "error.not_implemented")),
            // The system file dialog belongs to the app's native side (`Core::pdf_choose`); a
            // core without one (the web build) has none.
            Call::PdfChoose(_) => Err(fail(ErrorCode::NotImplemented, "error.not_implemented")),
            Call::PdfFile(a) => json(&self.pdf_file(&a.token, owner)?),
            // Reads a file: `Core::group` runs it without the engine.
            Call::PdfRead(_) => Err(internal("pdf.read runs through Core::pdf_read")),
            // The copy runs without the engine: `Core::group` sends `pdf.import` there.
            Call::PdfImport(_) => Err(internal("pdf.import runs through Core::pdf_import")),
            Call::PdfStore(_) => Err(internal("pdf.store runs through Core::pdf_store")),
            Call::PdfRemove(a) => json(&self.pdf_remove(a)?),
            Call::BlobRead(a) => self.blob_read(a).map(|Binary(b)| Reply::Bytes(b)),
            Call::SearchFind(a) => json(&self.search_find(a)?),
            Call::SearchSetPdfText(a) => {
                self.search_set_pdf_text(a)?;
                json(&())
            }
            Call::SearchRebuild(a) => json(&self.search_rebuild(a)?),
            Call::TypesetGet(a) => json(&self.typeset_get(a)?),
            Call::ReadingAccept(a) => json(&self.reading_accept(a)?),
            Call::ReadingCorrect(a) => json(&self.reading_correct(a)?),
            Call::ReadingCorrectSame(a) => json(&self.reading_correct_same(a)?),
            Call::ReadingSetType(a) => json(&self.reading_set_type(a)?),
            Call::ReadingRetry(a) => json(&self.reading_retry(a)?),
            Call::ReaderStatusGet(_) => json(&self.reader_status()?),
            Call::ReaderDownload(_) => json(&self.reader_download()?),
            Call::ReaderRetry(_) => json(&self.reader_retry()?),
            Call::ExportInfo(a) => json(&self.export_info(a)?),
            Call::ExportChoose(a) => json(&self.export_choose(a)?),
            Call::ExportRun(a) => json(&self.export_run(a)?),
            Call::ExportCancel(a) => json(&self.export_cancel(a, owner)?),
            Call::ExportRead(a) => self.export_read(a, owner).map(|Binary(b)| Reply::Bytes(b)),
            // The home server's calls wait for the network and run outside the engine
            // (`Core::server_call`); a core without sockets (the web build) has none.
            Call::ServerStatusGet(_)
            | Call::ServerCheck(_)
            | Call::ServerConnect(_)
            | Call::ServerRetry(_)
            | Call::ServerPairCode(_)
            | Call::ServerDevices(_)
            | Call::ServerDeviceRevoke(_) => {
                Err(fail(ErrorCode::NotImplemented, "error.not_implemented"))
            }
            Call::ExportSlide(a) => json(&self.export_slide(a, payload, owner)?),
        }
    }

    fn session_open(&mut self, owner: Option<&str>) -> paigares_model::ops::SessionOpened {
        // A window needs one session. One that keeps opening them (a broken or hostile page)
        // loses its oldest, so the sessions of an owner stay bounded and nothing else suffers.
        // Session ids are UUIDv7 from one generator: the smallest is the oldest.
        if let Some(owner) = owner {
            loop {
                let mine = || {
                    self.sessions
                        .iter()
                        .filter(|(_, s)| s.owner.as_deref() == Some(owner))
                };
                if mine().count() < SESSIONS_MAX {
                    break;
                }
                let Some(oldest) = mine().map(|(id, _)| *id).min() else {
                    break;
                };
                if let Some(s) = self.sessions.remove(&oldest) {
                    self.batch.closed.push((oldest, s));
                }
            }
        }
        let session = SessionId(self.new_id());
        let mut peer = [0u8; 8];
        self.env.random(&mut peer);
        // Loro reserves the highest peer id.
        let peer = u64::from_le_bytes(peer) >> 1;
        self.sessions.insert(
            session,
            Session {
                peer,
                journal: Journal::default(),
                replicas: HashMap::new(),
                owner: owner.map(str::to_owned),
            },
        );
        self.batch.opened.push(session);
        paigares_model::ops::SessionOpened {
            session,
            user: self.user,
            undo_limit: paigares_model::ops::UNDO_LIMIT,
        }
    }

    fn prefs(&mut self) -> Result<Prefs, ApiError> {
        let mut prefs = Prefs::default();
        private::read_prefs(&self.doc(self.private)?, &mut prefs);
        self.device_prefs.overlay(&mut prefs);
        Ok(prefs)
    }
}

/// Turns a call frame (`docs/api/test1.md`, "Call frame") into a request.
pub(crate) fn request_from_frame(owner: Option<String>, frame: &[u8]) -> Result<Request, ApiError> {
    let frame = CallFrame::decode(frame).map_err(|e| e.into_frame_error())?;
    let args = serde_json::from_slice(frame.args).map_err(|e| {
        ApiError::new(ErrorCode::BadRequest)
            .with_key("error.bad_arguments")
            .with_param("command", frame.name)
            .with_param("reason", e.to_string())
    })?;
    Ok(Request {
        owner,
        name: frame.name.to_owned(),
        args,
        payload: frame.payload.to_vec(),
    })
}
