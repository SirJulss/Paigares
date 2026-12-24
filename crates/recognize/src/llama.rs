//! The reader that asks a local llama-server: [`LlamaRecognizer`].

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use paigares_model::RegionKind;
use paigares_model::reading::ReaderStatus;
use paigares_model::{Accel, CancelToken};

use crate::chat::{RawReply, ask, interpret_crop, request_body_for};
use crate::http::HttpError;
use crate::manifest::{Manifest, PromptSet, Role};
use crate::supervisor::{ServerConfig, ServerState, Supervisor, Transport};
use crate::{
    BoxFuture, CPU_SLOTS, CropJob, Reading, RecError, Recognizer, RecognizerInfo, timeout_ms,
};

/// A timeout grows at most to this many times the table's value.
const MAX_TIMEOUT_SCALE: u32 = 8;
/// Durations remembered for the measured timeout.
const REMEMBERED: usize = 32;

/// Where the files of a model are.
#[derive(Clone, Debug)]
pub struct LlamaConfig {
    /// The llama-server binary (see [`crate::find_llama_server`]).
    pub binary: PathBuf,
    /// The models directory: each file is at `<models_dir>/<entry id>/<file>`.
    pub models_dir: PathBuf,
    /// A private directory for the socket, the log and the pid file.
    pub run_dir: PathBuf,
    /// Manifest id of the model to read with.
    pub model: String,
    /// Unix socket or loopback TCP.
    pub transport: Transport,
}

/// Reads crops with one model through a supervised llama-server.
pub struct LlamaRecognizer {
    supervisor: Supervisor,
    model: String,
    prompts: PromptSet,
    formula_model: bool,
    /// Doubles with every timeout, so a slow machine is not marked "unreadable" for being slow.
    timeout_scale: AtomicU32,
    /// Bytes of the weights and the projector (expected sizes; 0 when not from the manifest).
    sizes: [u64; 2],
    /// One crop at a time: a CPU has one slot, and a second request must not meet a server that
    /// is being restarted for another thread count.
    one_at_a_time: Mutex<()>,
    /// Replaces the table's timeout (tests).
    base_timeout: Option<Duration>,
    /// The last durations in ms, for max(table, 3 × measured).
    durations: Mutex<VecDeque<u32>>,
}

impl LlamaRecognizer {
    /// A reader for the model `cfg.model` of the manifest. Nothing is started yet; the files
    /// are looked for when the first crop is read.
    pub fn new(manifest: &Manifest, cfg: LlamaConfig) -> Result<LlamaRecognizer, RecError> {
        let spec = manifest
            .model(&cfg.model)
            .ok_or_else(|| RecError::Backend(format!("the manifest has no model {}", cfg.model)))?;
        let file =
            |entry: &crate::manifest::ModelEntry| cfg.models_dir.join(&entry.id).join(&entry.file);
        let mut server = ServerConfig::new(
            cfg.binary.clone(),
            file(spec.model),
            file(spec.projector),
            spec.llama_args(),
            cfg.run_dir.clone(),
        );
        server.transport = cfg.transport;
        let mut reader = LlamaRecognizer::with_server(
            server,
            spec.id(),
            spec.prompts.clone(),
            spec.model.role == Role::Math,
        );
        reader.sizes = [spec.model.size, spec.projector.size];
        Ok(reader)
    }

    /// A reader on an explicit server configuration (tests, and models outside the manifest's
    /// directory layout).
    pub fn with_server(
        server: ServerConfig,
        model: &str,
        prompts: PromptSet,
        formula_model: bool,
    ) -> LlamaRecognizer {
        LlamaRecognizer {
            supervisor: Supervisor::new(server),
            model: model.to_string(),
            prompts,
            formula_model,
            timeout_scale: AtomicU32::new(1),
            sizes: [0, 0],
            one_at_a_time: Mutex::new(()),
            base_timeout: None,
            durations: Mutex::new(VecDeque::new()),
        }
    }

    /// Uses `base` instead of the table's timeout for every kind; for tests against a fake
    /// server.
    pub fn with_base_timeout(mut self, base: Duration) -> LlamaRecognizer {
        self.base_timeout = Some(base);
        self
    }

    /// Asks with `prompts` instead of the model's own set: for comparing prompt sets on the same
    /// crops (`examples/record_replies.rs`). Jobs then carry that set's version.
    pub fn with_prompts(mut self, prompts: PromptSet) -> LlamaRecognizer {
        self.prompts = prompts;
        self
    }

    /// The supervisor of the child process.
    pub fn supervisor(&self) -> &Supervisor {
        &self.supervisor
    }

    /// What the llama-server is doing.
    pub fn state(&self) -> ServerState {
        self.supervisor.state()
    }

    /// Whether the weights and the projector are on disk (with the manifest's sizes, when the
    /// reader was made from the manifest).
    pub fn installed(&self) -> bool {
        let cfg = self.supervisor.config();
        [&cfg.model, &cfg.mmproj]
            .iter()
            .zip(self.sizes)
            .all(|(path, size)| {
                std::fs::metadata(path).is_ok_and(|m| m.is_file() && (size == 0 || m.len() == size))
            })
    }

    /// The reader's state for `reader.status`: `no_model` while the files are missing,
    /// `no_runtime` while llama-server is, `failing` once it failed twice in a row and until it
    /// replies, `starting` while it loads, otherwise `ready` (it starts with the first crop, and
    /// again with the next one after a single failure). `downloading` is reported by whoever
    /// runs the download.
    pub fn reader_status(&self) -> ReaderStatus {
        let model = self.model.clone();
        if !self.installed() {
            return ReaderStatus::NoModel {
                model,
                size: self.sizes.iter().sum(),
                error: None,
            };
        }
        if !self.supervisor.config().binary.is_file() {
            return ReaderStatus::NoRuntime;
        }
        if let Some(reason) = self.supervisor.failing() {
            return ReaderStatus::Failing { reason };
        }
        match self.supervisor.state() {
            ServerState::Starting => ReaderStatus::Starting,
            ServerState::Stopped | ServerState::Ready | ServerState::Failed(_) => {
                ReaderStatus::Ready {
                    model,
                    server: false,
                }
            }
        }
    }

    /// Stops the llama-server and frees its memory; the next crop starts it again.
    pub fn stop(&self) {
        self.supervisor.stop();
    }

    /// The version of the prompt set, for [`CropJob::prompt`].
    pub fn prompt_version(&self) -> u16 {
        self.prompts.version
    }

    /// The time one crop of this kind may take. The table's value is a guess until this machine
    /// has read something (architecture §8: max(table, 3 × measured)):
    /// - before the first reading, eight times the table's value, so the first crop on a slow
    ///   or busy machine is not taken for a hung server;
    /// - after that, three times the slowest of the last readings, at least the table's value;
    /// - doubled per timeout, and never more than eight times the table's value.
    pub fn timeout(&self, kind: RegionKind) -> Duration {
        let scale = u64::from(
            self.timeout_scale
                .load(Ordering::Relaxed)
                .clamp(1, MAX_TIMEOUT_SCALE),
        );
        let table = match self.base_timeout {
            Some(base) => u64::try_from(base.as_millis()).unwrap_or(u64::MAX),
            None => timeout_ms(kind),
        };
        let most = table.saturating_mul(u64::from(MAX_TIMEOUT_SCALE));
        let slowest = self.lock_durations().iter().copied().max();
        let ms = match slowest {
            None => most,
            Some(slowest) => table
                .max(u64::from(slowest) * 3)
                .saturating_mul(scale)
                .min(most),
        };
        Duration::from_millis(ms)
    }

    /// The longest a crop of this kind may ever take: eight times the table's value.
    fn longest_timeout(&self, kind: RegionKind) -> Duration {
        let table = match self.base_timeout {
            Some(base) => u64::try_from(base.as_millis()).unwrap_or(u64::MAX),
            None => timeout_ms(kind),
        };
        Duration::from_millis(table.saturating_mul(u64::from(MAX_TIMEOUT_SCALE)))
    }

    fn lock_durations(&self) -> std::sync::MutexGuard<'_, VecDeque<u32>> {
        self.durations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads one crop on the calling thread. Starts or restarts llama-server first if needed;
    /// loading the model does not count against the crop's timeout.
    pub fn read_blocking(&self, job: &CropJob, cancel: &CancelToken) -> Result<Reading, RecError> {
        let (raw, ms) = self.ask_blocking(job, cancel)?;
        interpret_crop(&raw, job, self.formula_model, ms)
    }

    /// The model's reply to one crop before cleanup, and the wall time in ms: what
    /// [`LlamaRecognizer::read_blocking`] turns into a reading, and what a recording keeps.
    pub fn ask_blocking(
        &self,
        job: &CropJob,
        cancel: &CancelToken,
    ) -> Result<(RawReply, u32), RecError> {
        if cancel.is_cancelled() {
            return Err(RecError::Cancelled);
        }
        if job.model != self.model {
            return Err(RecError::Backend(format!(
                "this reader runs {}, not {}",
                self.model, job.model
            )));
        }
        if job.prompt != self.prompts.version {
            return Err(RecError::Backend(format!(
                "the job asks for prompt version {}, the manifest has {}",
                job.prompt, self.prompts.version
            )));
        }
        let body = request_body_for(&self.prompts, job.kind, job.rows, job.lang, &job.png)?;
        let _slot = loop {
            match self.one_at_a_time.try_lock() {
                Ok(slot) => break slot,
                Err(std::sync::TryLockError::Poisoned(p)) => break p.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) if cancel.is_cancelled() => {
                    return Err(RecError::Cancelled);
                }
                Err(std::sync::TryLockError::WouldBlock) => {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        };
        // No server, and it never saw this crop: that is the program's failure, not one of the
        // crop's three tries.
        let access = self.supervisor.ensure_ready(cancel).map_err(|e| match e {
            RecError::Cancelled | RecError::Unavailable(_) => e,
            other => RecError::Unavailable(other.to_string()),
        })?;
        let t0 = Instant::now();
        let limit = self.timeout(job.kind);
        let deadline = t0 + limit;
        let raw = ask(
            &access.endpoint,
            access.key.as_deref(),
            &body,
            deadline,
            cancel,
        );
        let raw = match raw {
            Ok(raw) => {
                self.supervisor.note_reply();
                raw
            }
            Err(HttpError::Cancelled) => return Err(RecError::Cancelled),
            Err(HttpError::Timeout) => {
                // Even the longest timeout was not enough: the server is stuck, not slow.
                if limit >= self.longest_timeout(job.kind) {
                    self.supervisor.restart_stuck();
                }
                let _ =
                    self.timeout_scale
                        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |s| {
                            Some((s * 2).min(MAX_TIMEOUT_SCALE))
                        });
                return Err(RecError::Timeout);
            }
            Err(e) => {
                // A broken connection usually is a crashed server: before the next crop the
                // supervisor checks the child again and starts a new one if it is gone.
                if matches!(e, HttpError::Connect(_) | HttpError::Io(_)) {
                    self.supervisor.suspect();
                }
                return Err(RecError::Backend(e.to_string()));
            }
        };
        let ms = u32::try_from(t0.elapsed().as_millis()).unwrap_or(u32::MAX);
        {
            let mut d = self.lock_durations();
            d.push_back(ms);
            while d.len() > REMEMBERED {
                d.pop_front();
            }
        }
        Ok((raw, ms))
    }
}

impl Recognizer for LlamaRecognizer {
    fn info(&self) -> RecognizerInfo {
        RecognizerInfo {
            backend: "llama-server".into(),
            accel: Accel::Cpu,
            slots: CPU_SLOTS,
            models: vec![self.model.clone()],
        }
    }

    /// The future does all its work when it is polled and blocks that thread until the reading
    /// is there: poll it on the scheduler's worker (or with [`crate::block_on`]), never on a
    /// thread that serves the pen or the UI.
    fn read(&self, job: CropJob, cancel: CancelToken) -> BoxFuture<'_, Result<Reading, RecError>> {
        Box::pin(async move { self.read_blocking(&job, &cancel) })
    }

    fn pen_session(&self, active: bool) {
        self.supervisor.set_pen_session(active);
    }

    fn status(&self) -> Option<ReaderStatus> {
        Some(self.reader_status())
    }

    fn release(&self) {
        self.stop();
    }
}
