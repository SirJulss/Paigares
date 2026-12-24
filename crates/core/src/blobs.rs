//! The PDF files of a device and its home server (`paigares_sync::blob`, ADR-0052): a worker
//! thread beside the sync connection that fetches the blobs this device lacks and brings the
//! ones the server lacks, in pieces.
//!
//! - **What is needed** comes from the documents alone: every blob a course names as a page's
//!   background ([`Engine::blob_needs`]). There is no list of transfers to go wrong; after a
//!   restart, or when a document arrives before its file, the next round finds the same
//!   answer again.
//! - **Where a transfer stands** is the length of its partial file, here for a download and
//!   on the server for an upload, so a file goes on where it stopped, also after a restart
//!   of either side. Bytes become a blob only when they hash to its name.
//! - **Never in the way:** the engine is taken for moments (which blobs, an event at the
//!   end), never while a piece is on the network or on the disk, so strokes are saved as
//!   fast as without a transfer.
//! - **A round** runs while the device is connected: at the start, when a document was
//!   saved, and again after a pause while something is still missing (2 s, doubling to 60 s).

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use paigares_model::Hash;
use paigares_sync::blob::{
    BLOB_MAX_BYTES, BLOB_PIECE_BYTES, BlobUpload, blob_path, parse_content_range,
};
use paigares_sync::transport::{self, Target, TransportError};

use crate::backing::BlobSink;
use crate::engine::Engine;

/// The owner of this device's partial downloads in its blob store.
const DOWNLOAD: &str = "download";
/// The first pause before a round is tried again, and the longest.
const RETRY_MS: u64 = 2_000;
const RETRY_MAX_MS: u64 = 60_000;

/// Wakes the worker.
#[derive(Default)]
pub(crate) struct Signal {
    woken: Mutex<bool>,
    cond: Condvar,
}

impl Signal {
    pub(crate) fn wake(&self) {
        *self.woken.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.cond.notify_all();
    }

    /// Waits until woken, at most `ms`.
    fn wait(&self, ms: Option<u64>) {
        let mut woken = self.woken.lock().unwrap_or_else(|e| e.into_inner());
        if !*woken {
            woken = match ms {
                Some(ms) => {
                    self.cond
                        .wait_timeout(woken, Duration::from_millis(ms))
                        .unwrap_or_else(|e| e.into_inner())
                        .0
                }
                None => self.cond.wait(woken).unwrap_or_else(|e| e.into_inner()),
            };
        }
        *woken = false;
    }
}

/// What the worker needs of the device's link to its server.
pub(crate) trait Reach: Send + 'static {
    /// The server and the device token while the device is connected; `None` otherwise.
    fn server(&mut self) -> Option<(Target, String)>;
}

/// The running worker; [`Transfers::stop`] ends it.
pub(crate) struct Transfers {
    stop: Arc<AtomicBool>,
    signal: Arc<Signal>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Transfers {
    /// Starts the worker; `None` when no thread is to be had (the next start tries again).
    pub(crate) fn spawn(engine: Weak<Mutex<Engine>>, reach: impl Reach) -> Option<Transfers> {
        let stop = Arc::new(AtomicBool::new(false));
        let signal = Arc::new(Signal::default());
        let worker = Worker {
            engine,
            reach: Box::new(reach),
            stop: stop.clone(),
            signal: signal.clone(),
            on_server: BTreeSet::new(),
            refused: BTreeSet::new(),
        };
        let thread = std::thread::Builder::new()
            .name("paigares-blobs".into())
            .spawn(move || worker.run())
            .ok()?;
        Some(Transfers {
            stop,
            signal,
            thread: Some(thread),
        })
    }

    /// The handle that wakes the worker: a document was saved, or the connection changed.
    pub(crate) fn signal(&self) -> Arc<Signal> {
        self.signal.clone()
    }

    /// Ends the worker without waiting for it: a piece on the network may take as long as
    /// its timeout, and nobody who removes the server or closes the app should wait for
    /// that. The worker holds the core weakly, asks nothing new, and what its last piece
    /// writes is a partial file, checked like any other when it is complete.
    pub(crate) fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.signal.wake();
        drop(self.thread.take());
    }
}

/// How a round ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    /// Everything this device needs is here and on the server.
    Done,
    /// Something is still missing: try again after a pause.
    Again,
    /// Not connected: wait to be woken.
    Away,
    /// The core is gone.
    Over,
}

/// How one transfer ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Moved {
    Done,
    /// The other side does not have it (a download), or will never take it (an upload).
    Never,
    /// It did not get through this time.
    Later,
    /// The server knows no blob routes or refuses the token: no use asking on.
    Stop,
}

struct Worker {
    engine: Weak<Mutex<Engine>>,
    reach: Box<dyn Reach>,
    stop: Arc<AtomicBool>,
    signal: Arc<Signal>,
    /// Blobs the server said it has, during this connection.
    on_server: BTreeSet<Hash>,
    /// Blobs the server will not take (too large for it, or not what their name says).
    refused: BTreeSet<Hash>,
}

impl Worker {
    fn with<T>(&self, f: impl FnOnce(&mut Engine) -> T) -> Option<T> {
        let engine = self.engine.upgrade()?;
        let mut engine = engine.lock().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut engine))
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn run(mut self) {
        let mut pause = RETRY_MS;
        while !self.stopped() {
            match self.round() {
                Round::Over => return,
                Round::Done => {
                    pause = RETRY_MS;
                    self.signal.wait(None);
                }
                Round::Away => {
                    pause = RETRY_MS;
                    // What the server has may differ on the next connection (a restored
                    // backup), and the device may be paired with another one by then.
                    self.on_server.clear();
                    self.refused.clear();
                    self.signal.wait(None);
                }
                Round::Again => {
                    self.signal.wait(Some(pause));
                    pause = (pause * 2).min(RETRY_MAX_MS);
                }
            }
        }
    }

    fn round(&mut self) -> Round {
        // One course at a time, so the engine is free between two of them.
        loop {
            match self.with(|e| e.scan_for_blobs()) {
                None => return Round::Over,
                Some(true) => {}
                Some(false) => break,
            }
        }
        let Some((needs, blobs)) = self.with(|e| (e.blob_needs(), e.blob_sink())) else {
            return Round::Over;
        };
        let Some(blobs) = blobs else {
            return Round::Done;
        };
        let Some((target, token)) = self.reach.server() else {
            let _ = self.with(|e| e.blob_waits_clear());
            return Round::Away;
        };
        let held = |hash: &Hash| matches!(blobs.size(hash), Ok(Some(_)));
        let mut again = false;
        // What the person waits for first: the files this device lacks.
        for hash in needs.iter().filter(|h| !held(h)) {
            if self.stopped() {
                return Round::Over;
            }
            let _ = self.with(|e| e.blob_wait(*hash, Some(false)));
            match fetch(&target, &token, blobs.as_ref(), hash, &self.stop) {
                Moved::Done => {
                    self.on_server.insert(*hash);
                    let _ = self.with(|e| e.blob_arrived(*hash));
                }
                Moved::Never => {
                    let _ = self.with(|e| e.blob_wait(*hash, Some(true)));
                    again = true;
                }
                Moved::Later => again = true,
                Moved::Stop => return Round::Again,
            }
        }
        for hash in needs.iter().filter(|h| held(h)) {
            if self.stopped() {
                return Round::Over;
            }
            if self.on_server.contains(hash) || self.refused.contains(hash) {
                continue;
            }
            match bring(&target, &token, blobs.as_ref(), hash, &self.stop) {
                Moved::Done => {
                    self.on_server.insert(*hash);
                }
                Moved::Never => {
                    self.refused.insert(*hash);
                }
                Moved::Later => again = true,
                Moved::Stop => return Round::Again,
            }
        }
        if again { Round::Again } else { Round::Done }
    }
}

/// Fetches a blob piece by piece from where its partial file ends, and stores it when its
/// bytes hash to its name.
fn fetch(
    target: &Target,
    token: &str,
    blobs: &dyn BlobSink,
    hash: &Hash,
    stop: &AtomicBool,
) -> Moved {
    let path = blob_path(hash);
    loop {
        if stop.load(Ordering::SeqCst) {
            return Moved::Later;
        }
        let Ok(from) = blobs.part_len(DOWNLOAD, hash) else {
            return Moved::Later;
        };
        let answer = match transport::fetch_piece(target, &path, token, from) {
            Ok(answer) => answer,
            Err(_) => return Moved::Later,
        };
        match answer.status {
            200 | 206 => {}
            404 => return Moved::Never,
            // The partial file is longer than the blob: it was never this blob's.
            400 if from > 0 => {
                let _ = blobs.part_drop(DOWNLOAD, hash);
                continue;
            }
            401 | 403 => return Moved::Stop,
            _ => return Moved::Later,
        }
        let Some((range, size)) = answer
            .content_range
            .as_deref()
            .and_then(parse_content_range)
        else {
            return Moved::Later;
        };
        let piece = answer.body;
        let fits = match range {
            Some((first, last)) => first == from && last - first + 1 == piece.len() as u64,
            None => piece.is_empty() && from == 0,
        };
        if size > BLOB_MAX_BYTES || !fits || piece.len() > BLOB_PIECE_BYTES {
            let _ = blobs.part_drop(DOWNLOAD, hash);
            return Moved::Later;
        }
        let end = match blobs.part_append(DOWNLOAD, hash, from, &piece) {
            Ok(end) if end == from + piece.len() as u64 => end,
            _ => return Moved::Later,
        };
        if end >= size {
            return match blobs.part_finish(DOWNLOAD, hash) {
                Ok(true) => Moved::Done,
                // Not the bytes the name promises: nothing is kept; asked for again later.
                _ => Moved::Later,
            };
        }
        if piece.is_empty() {
            return Moved::Later;
        }
    }
}

/// Brings a blob to the server piece by piece, from where the server's copy ends.
fn bring(
    target: &Target,
    token: &str,
    blobs: &dyn BlobSink,
    hash: &Hash,
    stop: &AtomicBool,
) -> Moved {
    let path = blob_path(hash);
    let Ok(Some(size)) = blobs.size(hash) else {
        return Moved::Later;
    };
    let stands = |answer: &transport::Response| serde_json::from_slice::<BlobUpload>(&answer.body);
    let asked = transport::request(target, "GET", &format!("{path}/upload"), Some(token), None);
    let mut at = match asked {
        Ok(answer) if answer.status == 200 => match stands(&answer) {
            Ok(s) if s.stored => return Moved::Done,
            Ok(s) => s.offset,
            Err(_) => return Moved::Later,
        },
        // A server from before the blob routes: the documents sync on without them.
        Ok(answer) if matches!(answer.status, 401 | 403 | 404 | 501) => return Moved::Stop,
        Ok(_) | Err(TransportError::Unreachable(_)) => return Moved::Later,
        Err(_) => return Moved::Stop,
    };
    let mut elsewhere = 0;
    loop {
        if stop.load(Ordering::SeqCst) {
            return Moved::Later;
        }
        if at > size {
            return Moved::Later;
        }
        let piece = match blobs.read_at(hash, at, BLOB_PIECE_BYTES) {
            Ok(Some(piece)) => piece,
            _ => return Moved::Later,
        };
        let sent = piece.len() as u64;
        let answer = match transport::bring_piece(target, &path, token, at, size, piece) {
            Ok(answer) => answer,
            Err(_) => return Moved::Later,
        };
        match (answer.status, stands(&answer)) {
            (200, Ok(s)) if s.stored => return Moved::Done,
            (200, Ok(s)) if s.offset == at + sent && sent > 0 => at = s.offset,
            // The server's copy ends elsewhere (another run brought more): go on from there.
            (409, Ok(s)) if elsewhere < 3 => {
                elsewhere += 1;
                at = s.offset;
            }
            // Too large for this server, or the stored file is not what its name says.
            (413 | 422, _) => return Moved::Never,
            (401 | 403 | 404, _) => return Moved::Stop,
            _ => return Moved::Later,
        }
    }
}
