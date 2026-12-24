//! # paigares-recognize
//!
//! Reading handwriting (plan "Erkennen und Korrigieren" and "Erkennung, Satz und Export",
//! architecture §8):
//! 1. A region is ready when the pen starts outside its band or after 1.5 s of quiet. Its key is
//!    the region hash plus the model; a reading that already exists is never requested again.
//! 2. **Crops** are rendered with tiny-skia from the same outline as the screen, black on white:
//!    text at an x-height of 32-40 px, formulas at 64-256 image tokens, labels at 64, never 1,024.
//! 3. **Reading** goes to `llama-server` (llama.cpp, a child process on a unix socket, `--poll 0
//!    --prio -1`, nice 10) with `n_probs: 5`, no thinking, streamed; dropping the stream cancels.
//! 4. **Cleanup** (port of 0.3 `cleanup.rs` without the `py_*` helpers), then a `ReadingV1` goes
//!    into the page document and syncs.
//!
//! One scheduler per machine: visible pages first, aging, one job on a CPU, nothing while the pen
//! is down and 300 ms after, two retries and then "Nicht lesbar". Models come from the compiled-in
//! manifest, pinned by Hugging Face revision and SHA-256; downloads resume.
//!
//! What is here (Test 3, ADR-0012, ADR-0013, ADR-0047):
//! - [`Recognizer`]: the one interface readings come through. [`LlamaRecognizer`] asks a
//!   llama-server it runs as a child process; [`ReplayRecognizer`] answers from recordings.
//! - [`Scheduler`]: the queue in front of a recognizer, with [`JobEvent`]s for the read loop.
//! - [`manifest`]: models, prompts and llama-server flags from `models/manifest.toml`.
//! - [`download`]: fetching model files, checked by SHA-256.
//! - [`guard`]: the check of a reading against the size of its crop. Handwriting is content to
//!   copy, never an instruction to the reader; a reading that is an answer instead of a
//!   transcription is marked unsure whatever the model was told. The backends here run it, and
//!   the read loop of the core runs it again on every reading it stores.
//! - [`cleanup`], [`chat`], [`http`], [`supervisor`], [`sha256`]: the parts the above are made of.
//!
//! Segmentation, crops and writing `ReadingV1` into the page document are not here: `geom` and
//! the core own them.

pub mod chat;
pub mod cleanup;
pub mod crop;
pub mod download;
pub mod guard;
pub mod http;
mod job;
mod llama;
pub mod manifest;
mod replay;
mod scheduler;
pub mod sha256;
pub mod supervisor;

use std::future::Future;
use std::pin::Pin;

use paigares_geom::segment::Signs;
use paigares_model::reading::{READING_VERSION, ReadBy, ReaderStatus, ReadingV1, RegionHash};
use paigares_model::{Accel, CancelToken, Lang, RegionKind};

pub use paigares_model::reading::Alt;

pub use chat::{CONFIDENCE_THRESHOLD, MAX_ALTERNATIVES, is_uncertain};
pub use llama::{LlamaConfig, LlamaRecognizer};
pub use manifest::{Manifest, ModelSpec, manifest};
pub use replay::{
    GOLDEN_RECORDINGS, INJECTION_RECORDINGS, Recording, ReplayRecognizer, parse_recordings,
};
pub use scheduler::{
    JobEvent, JobKey, PEN_SESSION_IDLE_MS, RETRY_BASE_MS, Scheduler, SchedulerConfig,
    SchedulerStatus, block_on,
};
pub use supervisor::{ServerState, Transport, find_llama_server};

pub use job::{
    CPU_SLOTS, JobPriority, MAX_RETRIES, PEN_SETTLE_MS, QUIET_BEFORE_READING_MS, timeout_ms,
    token_cap,
};

/// A boxed future, so [`Recognizer`] can be used as a trait object.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A crop to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropJob {
    /// The region input hash; with the model it keys the reading.
    pub region: RegionHash,
    /// Line, formula, label or code.
    pub kind: RegionKind,
    /// The language to read in.
    pub lang: Lang,
    /// Model id from the manifest.
    pub model: String,
    /// Version of the prompt set.
    pub prompt: u16,
    /// The crop, PNG encoded, black on white.
    pub png: Vec<u8>,
    /// What the ink of a formula has between tall brackets, as the segmentation saw it: the
    /// reader is asked with the task for it, where its prompt set has one. No part of the region
    /// hash: the strokes decide it.
    pub rows: Rows,
}

/// Rows of writing between a pair of tall brackets, as a formula's ink shows them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rows {
    /// None.
    #[default]
    None,
    /// A matrix or a column vector, or matrices of several kinds.
    Brackets,
    /// Only determinants: straight bars enclose the rows.
    Bars,
    /// Only augmented matrices: a line runs down between the columns.
    Ruled,
}

impl From<Signs> for Rows {
    /// The kind all matrices of the ink share; one of its own is only named where the segmentation
    /// described every one of them.
    fn from(signs: Signs) -> Rows {
        let n = usize::from(signs.matrices);
        if n == 0 {
            return Rows::None;
        }
        match signs.grids.get(..n) {
            Some(grids) if grids.iter().all(|g| g.bars && !g.ruled) => Rows::Bars,
            Some(grids) if grids.iter().all(|g| g.ruled && !g.bars) => Rows::Ruled,
            _ => Rows::Brackets,
        }
    }
}

/// What a model read, before it is stored as `ReadingV1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The text (LaTeX for formulas), after cleanup.
    pub text: String,
    /// Mean of `token_conf`.
    pub conf: u8,
    /// Per token how likely the text goes on as it was read, in percent, for the dotted
    /// underline of unsure parts.
    pub token_conf: Vec<u8>,
    /// Up to three alternatives.
    pub alts: Vec<Alt>,
    /// Time the model took, in ms.
    pub ms: u32,
}

impl Reading {
    /// The reading as it is stored in the page (`paigares_model::reading::ReadingV1`). The job
    /// says model, prompt version, kind and language; the caller adds the segmentation kernel
    /// that cut the region, who read and when (ms since the Unix epoch).
    pub fn to_v1(&self, job: &CropJob, kernel: u16, by: ReadBy, at: u64) -> ReadingV1 {
        ReadingV1 {
            v: READING_VERSION,
            text: self.text.clone(),
            conf: self.conf,
            tok: self.token_conf.clone(),
            alts: self.alts.clone(),
            model: job.model.clone(),
            prompt: job.prompt,
            kernel,
            kind: job.kind,
            lang: job.lang,
            by,
            at,
            ms: self.ms,
        }
    }
}

/// A recognition backend as reported in the capabilities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognizerInfo {
    /// For example `llama-server`.
    pub backend: String,
    /// Hardware.
    pub accel: Accel,
    /// Parallel jobs.
    pub slots: u16,
    /// Loaded models.
    pub models: Vec<String>,
}

/// Why a read failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecError {
    /// The strokes changed or the job was dropped.
    #[error("the job was cancelled")]
    Cancelled,
    /// The model took longer than the timeout of the job's kind.
    #[error("the model did not answer in time")]
    Timeout,
    /// Reading this crop failed in the backend: a broken reply, an HTTP error, a crash while it
    /// was read.
    #[error("recognition backend failed: {0}")]
    Backend(String),
    /// The backend cannot read anything right now and the crop is not at fault: the model
    /// files are missing, llama-server does not start or ends while it loads, or it failed 5
    /// times in 60 s and the circuit breaker is open. The scheduler keeps such a job and tries
    /// again later.
    #[error("the reader is not available: {0}")]
    Unavailable(String),
    /// The output could not be cleaned up into a reading.
    #[error("the model output is not usable")]
    Unusable,
}

/// Something that reads crops: `llama-server` over a unix socket or TCP, a replay of recorded
/// readings for golden tests, or (Android fallback) an in-process runtime.
pub trait Recognizer: Send + Sync {
    /// Backend, hardware, slots and models.
    fn info(&self) -> RecognizerInfo;
    /// Reads one crop. Cancelling `cancel` ends the job with [`RecError::Cancelled`]. A backend
    /// that asks a model makes its reading with [`chat::interpret_crop`], so that an answer
    /// instead of a transcription is marked unsure ([`guard`]); whoever stores readings runs
    /// [`guard::check`] too and does not rely on the backend for it.
    fn read(&self, job: CropJob, cancel: CancelToken) -> BoxFuture<'_, Result<Reading, RecError>>;
    /// The pen is in use (`true`) or has rested for a while (`false`): a local backend gives up
    /// half its threads during a pen session. Must return at once; the default does nothing.
    fn pen_session(&self, _active: bool) {}
    /// What the backend can do right now, for `reader.status`: `no_model`, `no_runtime`,
    /// `starting`, `ready`, or `failing` with the reason. `None`, the default, for a backend that
    /// is always ready, such as a replay. Must return at once.
    fn status(&self) -> Option<ReaderStatus> {
        None
    }
    /// Lets go of what the backend holds between crops (a model in memory) because nobody
    /// reads for now; the next crop takes it again. The default does nothing.
    fn release(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::{Context, Poll, Waker};

    /// Answers every crop with a fixed text, like the golden-test replay backend.
    struct Fixed;

    impl Recognizer for Fixed {
        fn info(&self) -> RecognizerInfo {
            RecognizerInfo {
                backend: "fixed".into(),
                accel: Accel::Cpu,
                slots: CPU_SLOTS,
                models: vec!["test".into()],
            }
        }

        fn read(
            &self,
            job: CropJob,
            cancel: CancelToken,
        ) -> BoxFuture<'_, Result<Reading, RecError>> {
            Box::pin(async move {
                if cancel.is_cancelled() {
                    return Err(RecError::Cancelled);
                }
                Ok(Reading {
                    text: format!("{:?} read by {}", job.kind, job.model),
                    conf: 90,
                    token_conf: vec![90],
                    alts: Vec::new(),
                    ms: 1,
                })
            })
        }
    }

    fn run<T>(mut fut: BoxFuture<'_, T>) -> T {
        let mut cx = Context::from_waker(Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => v,
            Poll::Pending => panic!("the test recognizer answers at once"),
        }
    }

    fn job() -> CropJob {
        CropJob {
            region: RegionHash([0; 16]),
            kind: RegionKind::Math,
            lang: Lang::De,
            model: "test".into(),
            prompt: 1,
            png: Vec::new(),
            rows: Rows::None,
        }
    }

    /// A determinant and an augmented matrix are asked for by name where all matrices of the
    /// formula are of that kind and each is described; else the task that names all kinds.
    #[test]
    fn the_strokes_say_which_matrix_is_asked_for() {
        use paigares_geom::segment::Grid;
        let plain = Grid::default();
        let bars = Grid {
            bars: true,
            ..plain
        };
        let ruled = Grid {
            ruled: true,
            ..plain
        };
        let rows = |matrices, grids| {
            Rows::from(Signs {
                matrices,
                grids,
                ..Signs::default()
            })
        };
        assert_eq!(rows(0, [plain; 4]), Rows::None);
        assert_eq!(rows(1, [plain; 4]), Rows::Brackets);
        assert_eq!(rows(1, [bars, plain, plain, plain]), Rows::Bars);
        assert_eq!(rows(2, [bars, plain, plain, plain]), Rows::Brackets);
        assert_eq!(rows(2, [bars, bars, plain, plain]), Rows::Bars);
        assert_eq!(rows(1, [ruled, plain, plain, plain]), Rows::Ruled);
        assert_eq!(rows(2, [ruled, bars, plain, plain]), Rows::Brackets);
        assert_eq!(rows(5, [bars; 4]), Rows::Brackets);
    }

    /// A reading of this crate passes the checks of the stored form.
    #[test]
    fn a_reading_becomes_a_valid_reading_v1() {
        let reading = Reading {
            text: "$q_0$".into(),
            conf: 80,
            token_conf: vec![99, 60, 99],
            alts: vec![Alt {
                text: "$9_0$".into(),
                conf: 70,
            }],
            ms: 1_234,
        };
        let mut job = job();
        job.model = manifest().default_reader().id().to_string();
        let v1 = reading.to_v1(&job, 7, ReadBy::Server, 1_800_000_000_000);
        assert_eq!(v1.check(), Ok(()));
        assert_eq!((v1.v, v1.kernel, v1.prompt, v1.ms), (1, 7, 1, 1_234));
        assert_eq!(
            (v1.kind, v1.lang, v1.tok.len()),
            (RegionKind::Math, Lang::De, 3)
        );
        assert_eq!(v1.is_uncertain(), is_uncertain(&reading));
        for spec in manifest().runnable() {
            assert!(
                paigares_model::reading::model_id_valid(spec.id()),
                "{}",
                spec.id()
            );
        }
    }

    #[test]
    fn a_recognizer_works_as_a_trait_object() {
        let backend: Box<dyn Recognizer> = Box::new(Fixed);
        assert_eq!(backend.info().slots, 1);
        let reading = run(backend.read(job(), CancelToken::new())).unwrap();
        assert_eq!(reading.text, "Math read by test");
        let cancel = CancelToken::new();
        cancel.cancel();
        assert_eq!(run(backend.read(job(), cancel)), Err(RecError::Cancelled));
    }
}
