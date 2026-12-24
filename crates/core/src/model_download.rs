//! The download of the reader's model (`reader.download`; ADR-0047; `docs/api/test3.md` §7).
//!
//! [`paigares_recognize::download`] fetches, continues and checks the files; here is what the
//! app adds. One download runs at a time, on a thread of its own, and only because somebody
//! asked. The read loop (`reader.rs`) starts it, reports it and takes the reader up when the
//! model is there; it is the only one that calls [`Download`].
//!
//! The thread never takes the engine, so nothing it does can hold up a command. It writes in
//! steps the disk keeps up with (`download::SYNC`), and it leaves [`RESERVE`] bytes of the disk
//! free: the ink that is written next must always fit.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use paigares_model::reading::ReaderStatus;
use paigares_model::{ApiError, CancelToken, ErrorCode};
use paigares_recognize::download::{
    CurlSource, FetchError, Source, Stopper, fetch_model, find_curl, models_dir, on_disk,
};
use paigares_recognize::manifest;
use paigares_recognize::manifest::ModelSpec;

/// What a download leaves free on the disk.
const RESERVE: u64 = paigares_store::DISK_RESERVE;
/// How often the running download looks at the free space.
const LOOK: Duration = Duration::from_millis(500);

/// Tells the free bytes of the disk a directory is on; `None` when unknown.
pub type FreeSpace = Box<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// What a download is made of: the model, where its bytes come from and how much room there is.
/// The app's is [`ModelSource::curl`]; tests put in their own ([`crate::Core::set_model_source`]).
pub struct ModelSource {
    /// The model: its files, with sizes and hashes.
    pub spec: ModelSpec<'static>,
    /// Makes the source of one download; `None` when nothing here can download.
    pub open: Box<dyn Fn() -> Option<Box<dyn Source + Send>> + Send + Sync>,
    /// How much room there is; a disk that does not say is given a try.
    pub free: FreeSpace,
}

impl ModelSource {
    /// The default reader of `models/manifest.toml`, through the system's `curl`.
    pub fn curl() -> ModelSource {
        ModelSource {
            spec: manifest().default_reader(),
            open: Box::new(|| {
                find_curl()?;
                Some(Box::new(CurlSource::default()))
            }),
            free: Box::new(paigares_store::free_space),
        }
    }

    /// The size of all files.
    pub(crate) fn size(&self) -> u64 {
        self.spec.files().iter().map(|f| f.size).sum()
    }
}

/// The download of one core.
#[derive(Default)]
pub(crate) struct Download {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    running: Option<Running>,
    /// Counts the downloads: what a thread that was told to stop still reports is not taken.
    no: u64,
    /// Why the last one ended without the model.
    error: Option<ApiError>,
    /// The newest one's thread; it may still be ending after `running` is gone.
    thread: Option<JoinHandle<()>>,
}

struct Running {
    cancel: CancelToken,
    stopper: Stopper,
    /// Bytes of all files.
    done: u64,
}

impl Download {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The state of a reader whose model is not there: `downloading`, or `no_model` with the
    /// reason the last download ended.
    pub fn status(&self, model: String, size: u64) -> ReaderStatus {
        let state = self.state();
        match &state.running {
            Some(running) => ReaderStatus::Downloading {
                model,
                done: running.done,
                size,
            },
            None => ReaderStatus::NoModel {
                model,
                size,
                error: state.error.clone(),
            },
        }
    }

    /// Starts a download into `<data_dir>/models`, unless one runs. `ended` is called on its
    /// thread when it is over, one way or the other.
    pub fn start(
        self: &Arc<Self>,
        source: Arc<ModelSource>,
        data_dir: PathBuf,
        ended: impl FnOnce() + Send + 'static,
    ) {
        if self.state().running.is_some() {
            return;
        }
        // Two threads must never write to the same file.
        self.join();
        let Some(bytes) = (source.open)() else {
            return;
        };
        let mut state = self.state();
        state.no += 1;
        state.error = None;
        let no = state.no;
        let cancel = CancelToken::new();
        state.running = Some(Running {
            cancel: cancel.clone(),
            stopper: bytes.stopper(),
            done: on_disk(&models_dir(&data_dir), &source.spec),
        });
        let this = self.clone();
        let thread = std::thread::Builder::new()
            .name("paigares-model-download".into())
            .spawn(move || {
                let error = this.run(no, &source, &data_dir, bytes, &cancel).err();
                {
                    let mut state = this.state();
                    if state.no == no {
                        state.running = None;
                        state.error = error;
                    }
                }
                ended();
            });
        match thread {
            Ok(thread) => state.thread = Some(thread),
            Err(_) => {
                state.running = None;
                state.error = Some(ApiError::new(ErrorCode::Unavailable));
            }
        }
    }

    /// The download itself, on its own thread.
    fn run(
        &self,
        no: u64,
        source: &ModelSource,
        data_dir: &Path,
        mut bytes: Box<dyn Source + Send>,
        cancel: &CancelToken,
    ) -> Result<(), ApiError> {
        let (models, size) = (models_dir(data_dir), source.size());
        let start = on_disk(&models, &source.spec);
        let no_space = |done: u64, free: u64| {
            ApiError::new(ErrorCode::StorageFull)
                .with_key("error.model_space")
                .with_param("needed", size.saturating_sub(done) + RESERVE)
                .with_param("free", free)
        };
        // Whether the rest fits beside `reserve`; a disk that does not say is given a try.
        let room = |done: u64, reserve: u64| match (source.free)(data_dir) {
            Some(free) if free < size.saturating_sub(done) + reserve => Err(no_space(done, free)),
            _ => Ok(()),
        };
        room(start, RESERVE)?;
        let mut files: Vec<(&str, u64)> = source
            .spec
            .files()
            .iter()
            .map(|f| (f.id.as_str(), 0))
            .collect();
        let mut full = None;
        let mut looked = Instant::now();
        let fetched = fetch_model(
            &source.spec,
            &models,
            bytes.as_mut(),
            cancel,
            &mut |progress| {
                for (id, done) in &mut files {
                    if *id == progress.id {
                        *done = progress.done;
                    }
                }
                // What is on the disk counts from the start, also while it is hashed.
                let done = files.iter().map(|(_, done)| done).sum::<u64>().max(start);
                {
                    let mut state = self.state();
                    if state.no == no
                        && let Some(running) = &mut state.running
                    {
                        running.done = done;
                    }
                }
                // Something else fills the disk: what is left belongs to the ink.
                if looked.elapsed() >= LOOK {
                    looked = Instant::now();
                    if let Err(e) = room(done, RESERVE / 2) {
                        full = Some(e);
                        cancel.cancel();
                    }
                }
            },
        );
        if let Some(full) = full {
            return Err(full);
        }
        fetched.map_err(|e| {
            let failed = |code, key: &str| ApiError::new(code).with_key(key);
            let error = match &e {
                FetchError::Io(_) => failed(ErrorCode::Unavailable, "error.model_network"),
                FetchError::Hash { .. } => failed(ErrorCode::Internal, "error.model_hash"),
                FetchError::Busy(_) => failed(ErrorCode::Conflict, "error.model_busy"),
                FetchError::Full(_) => no_space(
                    on_disk(&models, &source.spec),
                    (source.free)(data_dir).unwrap_or(0),
                ),
                FetchError::Disk(_) | FetchError::Cancelled => {
                    failed(ErrorCode::Internal, "error.model_write")
                }
            };
            // The other two name the data folder, which may carry the person's name.
            if let FetchError::Io(_) | FetchError::Hash { .. } = &e {
                eprintln!("paigares-core: the model was not loaded: {e}");
            }
            error
        })
    }

    /// Ends the download, if one runs; what it loaded stays on the disk. Returns at once.
    pub fn stop(&self) {
        let mut state = self.state();
        state.error = None;
        if let Some(running) = state.running.take() {
            state.no += 1;
            drop(state);
            running.cancel.cancel();
            (running.stopper)();
        }
    }

    /// Waits for the thread of a download that is over or was stopped.
    pub fn join(&self) {
        let thread = self.state().thread.take();
        if let Some(thread) = thread
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}
