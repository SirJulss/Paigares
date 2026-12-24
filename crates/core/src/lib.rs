//! # paigares-core
//!
//! One Rust core holds all data, logic and derived state (plan "Architektur", architecture §1).
//! It runs inside every Tauri app (role device), inside the home server (role hub) and later in a
//! browser worker (feature `web`, wasm32). The Svelte UI is only a view: it reaches the core
//! through one typed `Backend` interface (Tauri IPC in the apps, a WebSocket in browsers).
//!
//! What is here for Test 1 (`docs/api/test1.md` is the contract, `docs/core/` explains the
//! build):
//! - every command and query of the contract, as a handler in `engine`;
//! - main replicas of the Loro documents plus a session replica per window (its own Loro peer),
//!   so two windows never collide;
//! - one undo journal per session across pages (`journal`, `engine/undo.rs`);
//! - group commits: nothing is answered before it is durable, and a failed save changes nothing;
//! - [`CoreHandle`]: the core on its own thread, so IPC never blocks the WebView.
//!
//! For Test 2 the core is also a sync endpoint ([`sync`]): a device's main replicas export and
//! import updates for the sync client, and [`hub::HubCore`] keeps the home server's documents
//! with their `hub_seq` feed and checks every batch.
//!
//! A device also keeps its home server ([`server`], native builds): it pairs, holds the device
//! token and runs the sync connection of `paigares_sync::transport` on a thread of its own.
//!
//! For Test 3 a device reads its own handwriting ([`Core::reader_start`], `reader.rs`): a loop
//! on its own thread cuts changed pages into blocks, has a `Recognizer` read them and writes
//! the readings into the pages, without a command ever waiting for it.
//!
//! What grows here later: reading on the home server and routing of recognition jobs between
//! machines, accounts and access control on the hub.

mod backing;
#[cfg(feature = "native")]
pub mod backup;
#[cfg(feature = "native")]
mod blobs;
mod bounds;
#[cfg(feature = "native")]
mod choosing;
mod engine;
mod env;
#[cfg(feature = "native")]
mod exporting;
#[cfg(feature = "native")]
mod handle;
pub mod hub;
mod journal;
#[cfg(feature = "native")]
mod model_download;
#[cfg(feature = "native")]
mod native;
#[cfg(feature = "native")]
mod reader;
#[cfg(feature = "native")]
mod samples;
#[cfg(feature = "native")]
mod server;
pub mod sync;

use std::sync::{Arc, Mutex, MutexGuard};

use paigares_model::capabilities::{Capabilities, Limits, RecognitionCaps, TypesetCaps, WebCaps};
use paigares_model::ops::{Event, Operation, Topic};
use paigares_model::wire::{Binary, InkBatch};
use paigares_model::{ApiError, CoreRole, ErrorCode, RecognitionMode, WebMode};

pub use backing::{
    Backing, BackingError, BlobSink, DocMeta, FoundHit, FoundPage, HitPlace, HitWhat, IndexDoc,
    IndexSource, IndexState, MemoryBacking, PartAppended, PdfLine, Rank, SearchArgs, StoredDoc,
    Write,
};
#[cfg(feature = "native")]
pub use env::SystemEnv;
pub use env::{Env, ManualEnv};
#[cfg(feature = "native")]
pub use handle::{CoreHandle, Pending};
#[cfg(feature = "native")]
pub use native::SqliteBacking;
/// What a transfer leaves free on the disk, and the hook that lets a test say how full a
/// disk is.
#[cfg(feature = "native")]
pub use paigares_store::{DISK_RESERVE, pretend_free_space};

#[cfg(feature = "native")]
pub use choosing::OpenDialog;
use engine::Engine;
pub use engine::{DroppedFile, open_dropped};
pub use engine::{FOLDS_PER_SWITCH, SESSIONS_MAX, SLICE_LINES, SUBSCRIPTIONS_MAX, TOPICS_MAX};
pub use hub::{HubCore, HubOptions};
#[cfg(feature = "native")]
pub use model_download::{FreeSpace, ModelSource};
#[cfg(feature = "native")]
pub use paigares_recognize::{Recognizer, SchedulerConfig};
#[cfg(feature = "native")]
pub use paigares_sync::transport::Timing as SyncTiming;
#[cfg(feature = "native")]
pub use reader::{ReaderLoad, ReaderTiming};
#[cfg(feature = "native")]
pub use samples::SampleCounts;
#[cfg(feature = "native")]
pub use server::TOKEN_FILE;

/// The system save dialog of the app (`export.choose`, ADR-0017): it shows `name` in the folder
/// used last for exports and answers the chosen file, or `None` when the person cancelled. It may
/// block until the dialog closes; the core calls it off its queue.
pub trait SaveDialog: Send + Sync {
    /// Asks where the file goes.
    fn choose(&self, name: &str) -> Option<std::path::PathBuf>;
}
pub use sync::{Account, CoreReplicas};

/// The file name of a device's database inside its data directory (architecture §5.1).
pub const DATABASE_FILE: &str = "library.sqlite";

/// Tunables of a core. The defaults are the plan's values; tests lower them to reach the
/// edges quickly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// A document gets a snapshot after this many updates (plan: 500).
    pub snapshot_updates: u32,
    /// ... or after this many bytes of updates (plan: 1 MiB).
    pub snapshot_bytes: u64,
    /// Pages kept in memory; the least recently used ones are dropped first.
    pub max_loaded_pages: usize,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            snapshot_updates: 500,
            snapshot_bytes: 1024 * 1024,
            max_loaded_pages: 64,
        }
    }
}

/// One call: an operation of the contract by name, its JSON arguments and, for a
/// `command_bin`, the ink batch that goes with them.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The window (or other owner) the call comes from. Sessions it opens are closed by
    /// [`Core::release`] with the same owner.
    pub owner: Option<String>,
    /// The operation's wire name, `noun.verb`.
    pub name: String,
    /// The arguments.
    pub args: serde_json::Value,
    /// The ink batch of a `command_bin`; empty otherwise.
    pub payload: Vec<u8>,
}

impl Request {
    /// A call without bytes.
    pub fn json(name: &str, args: serde_json::Value) -> Request {
        Request {
            owner: None,
            name: name.to_owned(),
            args,
            payload: Vec::new(),
        }
    }

    /// Decodes a call frame (`docs/api/test1.md`, "Call frame").
    pub fn from_frame(owner: Option<String>, frame: &[u8]) -> Result<Request, ApiError> {
        engine::request_from_frame(owner, frame)
    }
}

/// The answer of a call: JSON, or the ink batch of a `query_bin`.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// A JSON answer (`null` for operations that answer nothing).
    Json(serde_json::Value),
    /// An ink batch.
    Bytes(Vec<u8>),
}

impl Reply {
    /// The JSON answer; `null` for bytes.
    pub fn into_json(self) -> serde_json::Value {
        match self {
            Reply::Json(v) => v,
            Reply::Bytes(_) => serde_json::Value::Null,
        }
    }

    /// The bytes of an ink batch; empty for JSON.
    pub fn into_bytes(self) -> Vec<u8> {
        match self {
            Reply::Json(_) => Vec::new(),
            Reply::Bytes(b) => b,
        }
    }
}

/// Receives the events of a subscription. It is called while the core is busy, right after a
/// group of commands was saved: it must hand the event on (a channel, a queue) and return,
/// never call the core.
pub type EventSink = Box<dyn Fn(&Event) + Send>;

/// Creates the data directory for its owner alone. A directory that is already there and open
/// to others is narrowed when it is ours: it holds the database, or nothing yet. A directory
/// with other things in it (someone pointed the app at a shared place) keeps its mode; the
/// database files in it are private either way (`paigares-store`).
#[cfg(all(feature = "native", unix))]
fn private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let mode = std::fs::metadata(dir)?.permissions().mode();
    if mode & 0o077 != 0 {
        let ours = dir.join(DATABASE_FILE).exists() || std::fs::read_dir(dir)?.next().is_none();
        if ours {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode & 0o700))?;
        }
    }
    Ok(())
}

#[cfg(all(feature = "native", not(unix)))]
fn private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// The core of one process.
pub struct Core {
    role: CoreRole,
    /// Shared with the export job, which delivers its events and ends under the lock.
    engine: Arc<Mutex<Engine>>,
    /// The device's home server (`server.rs`).
    #[cfg(feature = "native")]
    server: Arc<server::ServerLink>,
    /// The app's save dialog for `export.choose`; none in a browser or a test.
    save_dialog: Mutex<Option<Arc<dyn SaveDialog>>>,
    /// A save dialog is open (at most one at a time).
    #[cfg_attr(not(feature = "native"), allow(dead_code))]
    choosing: std::sync::atomic::AtomicBool,
    /// The read loop (`reader.rs`): it runs once [`Core::reader_start`] was called.
    #[cfg(feature = "native")]
    reader: Arc<reader::ReadLoop>,
    /// A `pdf.import` runs (at most one at a time).
    importing: std::sync::atomic::AtomicBool,
    /// The app's system file dialog for `pdf.choose`; none in a test.
    #[cfg(feature = "native")]
    open_dialog: Mutex<Option<Arc<dyn OpenDialog>>>,
    /// A `pdf.choose` dialog is open (at most one at a time).
    #[cfg(feature = "native")]
    opening: std::sync::atomic::AtomicBool,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core").field("role", &self.role).finish()
    }
}

impl Core {
    /// A core that keeps everything in memory, with the system clock.
    #[cfg(feature = "native")]
    pub fn new(role: CoreRole) -> Core {
        match Core::with(
            role,
            Box::new(MemoryBacking::new()),
            Arc::new(SystemEnv),
            Options::default(),
        ) {
            Ok(core) => core,
            // Empty memory storage has nothing that could fail to load.
            Err(e) => unreachable!("an empty in-memory core always opens: {e}"),
        }
    }

    /// Opens the core of a device on `<dir>/library.sqlite`, creating the directory and the
    /// database on the first start. Recovery after a crash happens here: SQLite replays its
    /// log, then the library is loaded and checked.
    ///
    /// On Unix the directory is created with mode 0700 and the database files with 0600, and
    /// a directory of ours that is open to others is narrowed (plan, threat "Lokale Apps greifen
    /// auf Notizen zu").
    #[cfg(feature = "native")]
    pub fn open(role: CoreRole, dir: &std::path::Path) -> Result<Core, ApiError> {
        // A restore that stopped between its two renames is finished, never replaced by an
        // empty library.
        backup::finish_restore(dir)?;
        private_dir(dir).map_err(engine::internal)?;
        // Before anything is written; fails while a restore replaces the directory.
        let lock = backup::lock_data_dir(dir)?;
        let backing = SqliteBacking::open(&dir.join(DATABASE_FILE))
            .map_err(engine::internal)?
            .holding(lock);
        let mut core = Core::with(
            role,
            Box::new(backing),
            Arc::new(SystemEnv),
            Options::default(),
        )?;
        // The device token lives next to the database (`server.rs`).
        core.server = Arc::new(server::ServerLink::new(Some(dir.to_owned())));
        // The model files live there too (`<dir>/models`, `paigares models fetch`).
        core.reader = Arc::new(reader::ReadLoop::new(&core.engine, Some(dir.to_owned())));
        Ok(core)
    }

    /// A core on the given storage, clock and randomness.
    pub fn with(
        role: CoreRole,
        backing: Box<dyn Backing>,
        env: Arc<dyn Env>,
        options: Options,
    ) -> Result<Core, ApiError> {
        let engine = Arc::new(Mutex::new(Engine::open(backing, env, options)?));
        Ok(Core {
            role,
            #[cfg(feature = "native")]
            reader: Arc::new(reader::ReadLoop::new(&engine, None)),
            engine,
            #[cfg(feature = "native")]
            server: Arc::new(server::ServerLink::new(None)),
            save_dialog: Mutex::new(None),
            choosing: std::sync::atomic::AtomicBool::new(false),
            importing: std::sync::atomic::AtomicBool::new(false),
            #[cfg(feature = "native")]
            open_dialog: Mutex::new(None),
            #[cfg(feature = "native")]
            opening: std::sync::atomic::AtomicBool::new(false),
        })
    }

    /// The engine. A panic while it was held leaves a group half-applied in memory at worst;
    /// the next group starts clean and the backing never saw the broken one.
    fn engine(&self) -> MutexGuard<'_, Engine> {
        self.engine.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Device or hub.
    pub fn role(&self) -> CoreRole {
        self.role
    }

    /// What this core can do right now.
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            protocol: paigares_model::PROTOCOL,
            role: self.role,
            user: None,
            input: None,
            web: WebCaps { mode: WebMode::Off },
            recognition: RecognitionCaps {
                mode: RecognitionMode::Off,
                accepts_device_pages: false,
                kernel: paigares_geom::KERNEL,
                models: Vec::new(),
                backend: None,
                queue: None,
            },
            typeset: TypesetCaps::default(),
            storage: None,
            limits: Limits::default(),
            models_mirror: false,
            features: Default::default(),
        }
    }

    /// Runs a command or query without bytes by name. It answers after the change is durable.
    pub fn call(
        &self,
        name: &str,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, ApiError> {
        self.request(&Request::json(name, args.clone()))
            .map(Reply::into_json)
    }

    /// Runs one call. It answers after the change is durable.
    pub fn request(&self, request: &Request) -> Result<Reply, ApiError> {
        self.group(std::slice::from_ref(request))
            .pop()
            .unwrap_or_else(|| Err(ApiError::new(ErrorCode::Internal)))
    }

    /// Runs an operation with its typed request and answer (Rust callers: tests, tools, later
    /// the hub). `batch` is the ink of a `command_bin`.
    pub fn run<O>(&self, request: &O, batch: Option<&InkBatch>) -> Result<O::Response, ApiError>
    where
        O: Operation,
        O::Response: serde::de::DeserializeOwned,
    {
        self.run_owned(None, request, batch)
    }

    /// [`Core::run`] as the window `owner` (its sessions and its dropped files).
    pub fn run_as<O>(
        &self,
        owner: &str,
        request: &O,
        batch: Option<&InkBatch>,
    ) -> Result<O::Response, ApiError>
    where
        O: Operation,
        O::Response: serde::de::DeserializeOwned,
    {
        self.run_owned(Some(owner.to_owned()), request, batch)
    }

    fn run_owned<O>(
        &self,
        owner: Option<String>,
        request: &O,
        batch: Option<&InkBatch>,
    ) -> Result<O::Response, ApiError>
    where
        O: Operation,
        O::Response: serde::de::DeserializeOwned,
    {
        let reply = self.request(&Request {
            owner,
            name: O::NAME.to_owned(),
            args: serde_json::to_value(request).map_err(engine::internal)?,
            payload: batch.map(InkBatch::encode).unwrap_or_default(),
        })?;
        serde_json::from_value(reply.into_json()).map_err(engine::internal)
    }

    /// Runs a `query_bin` and decodes the ink batch it answers.
    pub fn ink<O: Operation<Response = Binary>>(&self, request: &O) -> Result<InkBatch, ApiError> {
        let reply = self.request(&Request {
            owner: None,
            name: O::NAME.to_owned(),
            args: serde_json::to_value(request).map_err(engine::internal)?,
            payload: Vec::new(),
        })?;
        InkBatch::decode(&reply.into_bytes()).map_err(engine::internal)
    }

    /// Runs several calls as one group: they share one durable write (the plan's group commit).
    /// Either the whole group is saved, or every call of it answers the error of the save. A
    /// call that needs what came before it on disk (`search.find`) or runs outside any group
    /// ([`Core::runs_alone`]) cuts the group there: each part is then saved, or fails, on its own.
    pub fn group(&self, requests: &[Request]) -> Vec<Result<Reply, ApiError>> {
        // A call that reads a file (`pdf.read`, `pdf.import`) must not hold the engine meanwhile:
        // it runs on its own, in its place in the order, between the groups before and after it.
        let mut replies = Vec::with_capacity(requests.len());
        let mut rest = requests;
        while !rest.is_empty() {
            let n = rest.iter().position(Self::runs_alone).unwrap_or(rest.len());
            let (batch, after) = rest.split_at(n);
            if !batch.is_empty() {
                replies.extend(self.batch(batch));
            }
            if let Some((alone, after)) = after.split_first() {
                replies.push(self.run_alone(alone));
                rest = after;
            } else {
                rest = after;
            }
        }
        replies
    }

    fn batch(&self, requests: &[Request]) -> Vec<Result<Reply, ApiError>> {
        fn end(engine: &mut Engine, replies: &mut [Result<Reply, ApiError>]) {
            if let Err(e) = engine.end() {
                replies.fill(Err(e));
            }
        }
        let mut engine = self.engine();
        let mut replies = Vec::with_capacity(requests.len());
        // Where the answers of the running group start.
        let mut start = 0;
        engine.begin();
        for request in requests {
            // The search reads the index on disk, which follows a change when its group is saved.
            if request.name == paigares_model::search::SearchFind::NAME && engine.unsaved() {
                end(&mut engine, &mut replies[start..]);
                start = replies.len();
                engine.begin();
            }
            replies.push(engine.exec(request));
        }
        end(&mut engine, &mut replies[start..]);
        replies
    }

    /// Whether a call runs outside any group, because it reads a file and holds the engine only
    /// for moments (`pdf.read`, `pdf.import`), or waits for the person in a dialog
    /// (`pdf.choose`). [`CoreHandle`] runs these off the core's queue.
    pub fn runs_alone(request: &Request) -> bool {
        use paigares_model::pdf::{PdfImport, PdfRead, PdfStore};
        request.name == PdfImport::NAME
            || request.name == PdfStore::NAME
            || request.name == PdfRead::NAME
            || Self::waits_for_person(request)
            || Self::waits_for_network(request)
            || (cfg!(feature = "native")
                && (request.name == "export.run" || request.name == "export.choose"))
    }

    /// Sets the app's save dialog: from now on `export.choose` asks it where a file goes.
    pub fn set_save_dialog(&self, dialog: Arc<dyn SaveDialog>) {
        *self.save_dialog.lock().unwrap_or_else(|e| e.into_inner()) = Some(dialog);
    }

    /// Whether a call waits for a dialog the person closes (`pdf.choose`): [`CoreHandle`] gives
    /// it a thread of its own.
    pub fn waits_for_person(request: &Request) -> bool {
        cfg!(feature = "native")
            && request.name == <paigares_model::pdf::PdfChoose as Operation>::NAME
    }

    /// Whether a call talks to the home server (`server.*`): it waits for the network, so
    /// [`CoreHandle`] gives it a thread of its own.
    pub fn waits_for_network(request: &Request) -> bool {
        #[cfg(feature = "native")]
        {
            Self::is_server_call(&request.name)
        }
        #[cfg(not(feature = "native"))]
        {
            let _ = request;
            false
        }
    }

    /// How long an export waits for the next slide picture from the UI before it draws frames
    /// for the slides still missing (`SLIDE_WAIT_MS` by default; tests shorten it).
    pub fn set_export_slide_wait(&self, wait: std::time::Duration) {
        self.engine().exports.slide_wait = Some(wait);
    }

    /// Whether a call copies a file into the blob store (`pdf.store`, `pdf.import`):
    /// [`CoreHandle`] gives it a thread of its own, one at a time.
    pub fn copies_a_file(request: &Request) -> bool {
        use paigares_model::pdf::{PdfImport, PdfStore};
        request.name == PdfImport::NAME || request.name == PdfStore::NAME
    }

    /// Whether a `pdf.import` or a `pdf.store` runs now; another one is refused at once.
    pub fn import_running(&self) -> bool {
        self.importing.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn run_alone(&self, request: &Request) -> Result<Reply, ApiError> {
        #[cfg(feature = "native")]
        if Self::is_server_call(&request.name) {
            return self.server_call(request);
        }
        #[cfg(feature = "native")]
        if Self::waits_for_person(request) {
            return self.pdf_choose(request);
        }
        match request.name.as_str() {
            #[cfg(feature = "native")]
            "export.run" => self.export_run(request),
            #[cfg(feature = "native")]
            "export.choose" => self.export_choose(request),
            name if name == <paigares_model::pdf::PdfRead as Operation>::NAME => {
                self.pdf_read(request)
            }
            name if name == <paigares_model::pdf::PdfStore as Operation>::NAME => {
                self.pdf_store(request)
            }
            _ => self.pdf_import(request),
        }
    }

    /// Runs `body` as a group of its own.
    fn alone<T>(
        &self,
        name: &str,
        body: impl FnOnce(&mut Engine) -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let mut engine = self.engine();
        engine.begin();
        let result = engine.exec_with(name, body);
        engine.end()?;
        result
    }

    fn args<O: Operation + serde::de::DeserializeOwned>(request: &Request) -> Result<O, ApiError> {
        serde_json::from_value(request.args.clone()).map_err(|e| {
            paigares_model::ops::CallError::Args(e.to_string()).into_api_error(O::NAME)
        })
    }

    /// `pdf.read`: finds the file under the engine, reads it without.
    fn pdf_read(&self, request: &Request) -> Result<Reply, ApiError> {
        use paigares_model::pdf::PdfRead;
        let args: PdfRead = Self::args(request)?;
        let owner = request.owner.as_deref();
        let opened = self.alone(PdfRead::NAME, |e| e.pdf_read_file(&args, owner))?;
        let Binary(bytes) = engine::read_range(&opened, args.offset, args.len)?;
        Ok(Reply::Bytes(bytes))
    }

    /// Takes the one place an import or a copy has; `None` while another one runs.
    fn import_slot(&self) -> Option<impl Drop + '_> {
        use std::sync::atomic::Ordering;
        struct Running<'a>(&'a std::sync::atomic::AtomicBool);
        impl Drop for Running<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        self.importing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Running(&self.importing))
    }

    /// `pdf.store`: the copy of an import ahead of it. Marks the grant busy (engine), copies
    /// the file into the blob store (no engine, a fixed buffer), notes the blob in the grant
    /// (engine). Nothing a stroke needs is held while the file is copied, hashed and synced.
    fn pdf_store(&self, request: &Request) -> Result<Reply, ApiError> {
        use paigares_model::pdf::{PdfStore, PdfStored};
        let name = PdfStore::NAME;
        let args: PdfStore = Self::args(request)?;
        let owner = request.owner.as_deref();
        let Some(_running) = self.import_slot() else {
            return Err(ApiError::new(ErrorCode::Conflict).with_key("error.pdf_import_running"));
        };
        let (opened, sink) = self.alone(name, |e| {
            Ok((e.pdf_store_check(&args.token, owner)?, e.blob_sink()))
        })?;
        let copied = sink
            .ok_or_else(|| {
                ApiError::new(ErrorCode::NotImplemented).with_key("error.not_implemented")
            })
            .and_then(|sink| engine::copy_pdf(&opened, sink.as_ref()));
        let stored = self.alone(name, |e| {
            match &copied {
                Ok(blob) => e.pdf_stored(&args.token, *blob),
                Err(_) => e.pdf_unbusy(&args.token),
            }
            Ok(())
        });
        let blob = copied?;
        stored?;
        serde_json::to_value(PdfStored { blob })
            .map(Reply::Json)
            .map_err(engine::internal)
    }

    /// `pdf.import` in three parts: check and mark the grant busy (engine), copy the file into
    /// the blob store (no engine, a fixed buffer), write the pages (engine, one step). A file
    /// `pdf.store` copied is not copied again. One import at a time: another one meanwhile is
    /// refused at once. See `engine/pdf.rs`.
    fn pdf_import(&self, request: &Request) -> Result<Reply, ApiError> {
        use paigares_model::pdf::PdfImport;
        let name = PdfImport::NAME;
        let args: PdfImport = Self::args(request)?;
        let owner = request.owner.as_deref();
        let Some(_running) = self.import_slot() else {
            return Err(ApiError::new(ErrorCode::Conflict).with_key("error.pdf_import_running"));
        };
        let ((opened, stored), sink) =
            self.alone(name, |e| Ok((e.pdf_check(&args, owner)?, e.blob_sink())))?;
        let blob = match stored {
            Some(blob) => Ok(blob),
            None => sink
                .ok_or_else(|| {
                    ApiError::new(ErrorCode::NotImplemented).with_key("error.not_implemented")
                })
                .and_then(|sink| engine::copy_pdf(&opened, sink.as_ref())),
        };
        let done = blob.and_then(|blob| self.alone(name, |e| e.pdf_commit(&args, owner, blob)));
        let done = match done {
            Ok(done) => done,
            Err(e) => {
                let _ = self.alone(name, |en| {
                    en.pdf_unbusy(&args.token);
                    Ok(())
                });
                return Err(e);
            }
        };
        serde_json::to_value(done)
            .map(Reply::Json)
            .map_err(engine::internal)
    }

    /// Grants a file the app's native side received, dropped on the window `window`; that
    /// window learns of it through `file_dropped` (topic `files`) and imports it with the token.
    /// Opens the file on the calling thread ([`open_dropped`]).
    pub fn grant_file(&self, path: std::path::PathBuf, window: &str) -> String {
        self.grant_dropped(engine::open_dropped(&path), window)
    }

    /// Grants a file opened with [`open_dropped`] to the window `window`.
    pub fn grant_dropped(&self, file: DroppedFile, window: &str) -> String {
        let mut engine = self.engine();
        engine.begin();
        let token = engine.grant_file(file, window);
        // Nothing to save; `end` delivers the event.
        let _ = engine.end();
        token
    }

    /// Files are dragged over the window `window` (`over`), or the drag ended there with
    /// `dropped` files (0 when they left): that window hears `file_hover` (topic `files`) and
    /// shows or hides its drop hint.
    pub fn file_hover(&self, window: &str, over: bool, dropped: u32) {
        let mut engine = self.engine();
        engine.begin();
        engine.file_hover(window, over, dropped);
        // Nothing to save; `end` delivers the event.
        let _ = engine.end();
    }

    /// Checks that the search index, on disk and in memory, is exactly what the documents say
    /// for every document that does not wait, and that disk and memory agree on which wait
    /// (for tests and `verify`). The error names counts, never note content.
    pub fn check_search_index(&self) -> Result<(), String> {
        self.engine().check_index()
    }

    /// Documents the search index has not caught up with.
    pub fn index_pending(&self) -> usize {
        self.engine().index_pending()
    }

    /// Indexes waiting documents for about `budget_ms` milliseconds (at least one document)
    /// and answers how many still wait. [`CoreHandle`] calls it at quiet moments; tests call it
    /// until it answers 0.
    pub fn index_step(&self, budget_ms: u64) -> usize {
        self.engine().index_step(budget_ms)
    }

    /// Slices of background indexing in a row whose save failed (a full disk, say); 0 after
    /// one that worked. [`CoreHandle`] waits longer after each.
    pub fn index_failures(&self) -> u32 {
        self.engine().index_failures()
    }

    /// Subscribes `sink` to the events of `topics` and answers the subscription's id. More than
    /// [`TOPICS_MAX`] topics are refused; an owner's subscription beyond [`SUBSCRIPTIONS_MAX`]
    /// ends its oldest one.
    pub fn subscribe(
        &self,
        topics: Vec<Topic>,
        owner: Option<String>,
        sink: EventSink,
    ) -> Result<u32, ApiError> {
        self.engine().subscribe(topics, owner, sink)
    }

    /// Ends a subscription; unknown ids are ignored.
    pub fn unsubscribe(&self, id: u32) {
        self.engine().unsubscribe(id);
    }

    /// Closes every session and subscription of `owner`: its window closed or reloaded.
    pub fn release(&self, owner: &str) {
        self.engine().release(owner);
    }

    /// Moves the core onto its own thread and answers the handle to it.
    #[cfg(feature = "native")]
    pub fn spawn(self) -> CoreHandle {
        CoreHandle::spawn(Arc::new(self))
    }
}
