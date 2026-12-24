//! The PDF files of a device and its home server (`paigares_sync::blob`, ADR-0051): a worker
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
//! - **A round** asks the server while the device is connected: at once when the connection
//!   comes up and when the set of needed blobs changes, and otherwise, while something is
//!   still missing (the server does not have a file yet, knows no blob routes, or its disk
//!   is full), after a pause that doubles from 2 s to 5 min. Being woken by a save that
//!   changes nothing asks nothing. While nothing is missing the worker sleeps without a
//!   timer.
//! - **A blob no course names any more** is not needed: it is neither fetched nor brought,
//!   and what was fetched of it goes with the partial files nobody added to for a day.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use paigares_model::Hash;
use paigares_sync::blob::{
    BLOB_MAX_BYTES, BLOB_PIECE_BYTES, BlobUpload, blob_path, parse_content_range,
};
use paigares_sync::transport::{self, Target, TransportError};

use crate::backing::{BlobSink, PartAppended};
use crate::engine::Engine;

/// The owner of this device's partial downloads in its blob store.
const DOWNLOAD: &str = "download";
/// The first pause before a round is tried again, and the longest.
const RETRY_MS: u64 = 2_000;
const RETRY_MAX_MS: u64 = 300_000;
/// A partial download nobody added to for this long is dropped.
const PART_AGE_MAX: Duration = Duration::from_secs(paigares_sync::blob::BLOB_PART_AGE_MAX_S);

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
    /// Whether the device is connected to its server now. Asked on every wake, so it must
    /// cost nothing: no look-up of a name.
    fn connected(&mut self) -> bool;
    /// The server, at its address resolved and checked now, and the device token; `None`
    /// when the device is not connected or the address does not resolve. Asked only when a
    /// round is due.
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
            suspect: BTreeSet::new(),
            twice: BTreeSet::new(),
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
    /// A download whose bytes, fetched whole in this run, are not what its name says: the
    /// server's copy is spoiled, or they went wrong on the way.
    Spoiled,
    /// A download the server failed at: it may not be able to read its copy.
    Failed,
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
    /// Blobs that are left alone until the next connection: the server will not take them
    /// (too large for it, or not what their name says), or they came spoiled and it did not
    /// find its own copy to be.
    refused: BTreeSet<Hash>,
    /// Blobs that came spoiled, or not at all, and that the server has yet to look at: asked
    /// first in the next round, so that no file is fetched again just to find the same.
    suspect: BTreeSet<Hash>,
    /// Blobs that came spoiled during this connection although the server's copy is good.
    twice: BTreeSet<Hash>,
}

/// What the server says of its copy of a blob after a look at it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    /// It has none, or a spoiled one, which counts as none from now on.
    Missing,
    /// It is good.
    Good,
    /// Not said this time: no answer in time, or the server looks at another file.
    Later,
    /// It cannot tell, or knows no such request.
    Unknown,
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
        // What the last round that asked the server needed, and when the next one is due
        // although nothing changed; `None` while nothing is missing.
        let mut asked: Option<Vec<Hash>> = None;
        let mut due: Option<std::time::Instant> = None;
        let mut swept = false;
        while !self.stopped() {
            let Some(needs) = self.needs() else {
                return;
            };
            if !self.reach.connected() {
                // What the server has may differ on the next connection (a restored backup),
                // and the device may be paired with another one by then.
                let _ = self.with(|e| e.blob_waits_clear());
                self.on_server.clear();
                self.refused.clear();
                self.suspect.clear();
                self.twice.clear();
                (asked, due, pause) = (None, None, RETRY_MS);
                self.signal.wait(None);
                continue;
            }
            let news = asked.as_ref() != Some(&needs);
            if news {
                pause = RETRY_MS;
            }
            // The worker wakes with every saved stroke. Only a round that is due looks the
            // server's address up.
            if news || due.is_some_and(|at| std::time::Instant::now() >= at) {
                let round = match self.reach.server() {
                    Some((target, token)) => {
                        let round = self.round(&needs, &target, &token, !swept);
                        swept = true;
                        round
                    }
                    None => Round::Again,
                };
                asked = Some(needs);
                due = match round {
                    Round::Over => return,
                    Round::Done => None,
                    Round::Again => {
                        let at = std::time::Instant::now() + Duration::from_millis(pause);
                        pause = (pause * 2).min(RETRY_MAX_MS);
                        Some(at)
                    }
                };
            }
            let left = due.map(|at| {
                let left = at.saturating_duration_since(std::time::Instant::now());
                u64::try_from(left.as_millis()).unwrap_or(u64::MAX).max(1)
            });
            self.signal.wait(left);
        }
    }

    /// Every blob the courses name, after the courses saved since the last call were read:
    /// one course at a time, so the engine is free between two of them. `None` when the
    /// core is gone.
    fn needs(&self) -> Option<Vec<Hash>> {
        while self.with(|e| e.scan_for_blobs())? {}
        self.with(|e| e.blob_needs())
    }

    fn round(&mut self, needs: &[Hash], target: &Target, token: &str, sweep: bool) -> Round {
        let Some(blobs) = self.with(|e| e.blob_sink()) else {
            return Round::Over;
        };
        let Some(blobs) = blobs else {
            return Round::Done;
        };
        if sweep {
            let _ = blobs.part_sweep(PART_AGE_MAX);
        }
        let held = |hash: &Hash| matches!(blobs.size(hash), Ok(Some(_)));
        let mut again = false;
        // What the person waits for first: the files this device lacks.
        for hash in needs.iter().filter(|h| !held(h)) {
            if self.stopped() {
                return Round::Over;
            }
            if self.refused.contains(hash) {
                continue;
            }
            let moved = if self.suspect.remove(hash) {
                Moved::Spoiled
            } else {
                let _ = self.with(|e| e.blob_wait(*hash, Some(false)));
                fetch(target, token, blobs.as_ref(), hash, &self.stop)
            };
            match moved {
                Moved::Done => {
                    self.on_server.insert(*hash);
                    let _ = self.with(|e| e.blob_arrived(*hash));
                }
                Moved::Never => {
                    let _ = self.with(|e| e.blob_wait(*hash, Some(true)));
                    again = true;
                }
                Moved::Later => again = true,
                Moved::Spoiled | Moved::Failed => {
                    let said = look_again(target, token, hash);
                    let leave = moved == Moved::Spoiled
                        && match said {
                            // A device with a good copy brings it on its next connection;
                            // this one goes on asking, as for any file the server lacks.
                            Look::Missing => false,
                            // The bytes went wrong on the way: the file is fetched once more.
                            Look::Good => !self.twice.insert(*hash),
                            Look::Later => {
                                self.suspect.insert(*hash);
                                false
                            }
                            // The same bytes would come again.
                            Look::Unknown => true,
                        };
                    if leave {
                        self.refused.insert(*hash);
                    } else {
                        again = true;
                    }
                    // The page says then that the server does not have the file, which is as
                    // much as is true of one that is left alone.
                    if leave || said == Look::Missing {
                        let _ = self.with(|e| e.blob_wait(*hash, Some(true)));
                    }
                }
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
            match bring(target, token, blobs.as_ref(), hash, &self.stop) {
                Moved::Done => {
                    self.on_server.insert(*hash);
                }
                Moved::Never | Moved::Spoiled => {
                    self.refused.insert(*hash);
                }
                Moved::Later | Moved::Failed => again = true,
                Moved::Stop => return Round::Again,
            }
        }
        if again { Round::Again } else { Round::Done }
    }
}

/// Fetches a blob piece by piece from where its partial file ends, and stores it when its
/// bytes hash to its name. A partial file that holds every byte already is finished without
/// fetching one. Bytes that do not hash to the name are dropped: when some of them were
/// here before this run, the file is fetched once more from its start; when all came from
/// the server just now, its copy is spoiled.
fn fetch(
    target: &Target,
    token: &str,
    blobs: &dyn BlobSink,
    hash: &Hash,
    stop: &AtomicBool,
) -> Moved {
    let path = blob_path(hash);
    // Whether every byte of the partial file came from the server in this run.
    let mut fresh = matches!(blobs.part_len(DOWNLOAD, hash), Ok(0));
    let mut dropped = false;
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
            // The partial file is longer than the blob: it was never this blob's. Dropped
            // once; a file that cannot be dropped waits for the next round.
            400 if from > 0 && !dropped => {
                if blobs.part_drop(DOWNLOAD, hash).is_err() {
                    return Moved::Later;
                }
                (dropped, fresh) = (true, true);
                continue;
            }
            401 | 403 => return Moved::Stop,
            500 => return Moved::Failed,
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
            // Nothing is left to send: the partial file holds the whole blob.
            None => piece.is_empty() && from == size,
        };
        if size > BLOB_MAX_BYTES || !fits || piece.len() > BLOB_PIECE_BYTES {
            let _ = blobs.part_drop(DOWNLOAD, hash);
            return Moved::Later;
        }
        // A piece that would leave too little room on the disk is not written: later.
        let end = match blobs.part_append(DOWNLOAD, hash, from, &piece, None) {
            Ok(PartAppended::Len(end)) if end == from + piece.len() as u64 => end,
            _ => return Moved::Later,
        };
        if end < size {
            if piece.is_empty() {
                return Moved::Later;
            }
            continue;
        }
        match blobs.part_finish(DOWNLOAD, hash) {
            Ok(true) => return Moved::Done,
            // Not the bytes the name promises; nothing of them is kept.
            Ok(false) if fresh => return Moved::Spoiled,
            Ok(false) => fresh = true,
            Err(_) => return Moved::Later,
        }
    }
}

/// Has the server look at its copy of a blob that arrived spoiled or not at all.
fn look_again(target: &Target, token: &str, hash: &Hash) -> Look {
    let path = format!("{}/check", blob_path(hash));
    let Ok(answer) = transport::request(target, "POST", &path, Some(token), None) else {
        return Look::Later;
    };
    match answer.status {
        200 => match serde_json::from_slice::<BlobUpload>(&answer.body) {
            Ok(stands) if stands.stored => Look::Good,
            Ok(_) => Look::Missing,
            Err(_) => Look::Unknown,
        },
        429 => Look::Later,
        _ => Look::Unknown,
    }
}

/// Brings a blob to the server piece by piece, from where the server's copy ends. When the
/// server holds every byte and never checked them (it stopped in between), an empty piece
/// asks it to. When the server finds the bytes wrong, they are brought once more from the
/// start before the blob is given up for this connection.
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
    let (mut elsewhere, mut again) = (0, false);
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
            // What the server held was not the file (two runs wrote into one upload, say);
            // it dropped it. Once more from the start.
            (422, _) if !again => {
                again = true;
                at = 0;
            }
            // Too large for this server, or the file stored here is not what its name says.
            (413 | 422, _) => return Moved::Never,
            (401 | 403 | 404, _) => return Moved::Stop,
            _ => return Moved::Later,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;
    use crate::{Core, ManualEnv, MemoryBacking, Options};

    struct Counted {
        looked_up: Arc<AtomicUsize>,
    }

    impl Reach for Counted {
        fn connected(&mut self) -> bool {
            true
        }
        fn server(&mut self) -> Option<(Target, String)> {
            self.looked_up.fetch_add(1, Ordering::SeqCst);
            None
        }
    }

    /// Review of PR 151, finding 6: the worker wakes with every saved stroke and looked the
    /// server's address up each time, one `getaddrinfo` per stroke for a server with a name.
    /// Now a wake that changes nothing looks nothing up.
    #[test]
    fn a_wake_that_changes_nothing_looks_no_address_up() {
        let core = Core::with(
            paigares_model::CoreRole::Device,
            Box::new(MemoryBacking::new()),
            Arc::new(ManualEnv::new(1, 1_800_000_000_000)),
            Options::default(),
        )
        .unwrap();
        let looked_up = Arc::new(AtomicUsize::new(0));
        let reach = Counted {
            looked_up: looked_up.clone(),
        };
        let transfers = Transfers::spawn(Arc::downgrade(&core.engine), reach).unwrap();
        let signal = transfers.signal();
        let patience = std::time::Instant::now() + Duration::from_secs(10);
        while looked_up.load(Ordering::SeqCst) == 0 {
            assert!(
                std::time::Instant::now() < patience,
                "the first round never ran"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        // Forty saved strokes, well inside the pause before the round is tried again.
        for _ in 0..40 {
            signal.wake();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            looked_up.load(Ordering::SeqCst),
            1,
            "only the round that was due asked for the address"
        );
        transfers.stop();
    }

    /// A server that answers each request with what `answer` makes of its method and path, and
    /// the requests it got.
    fn server(
        answer: impl Fn(&str, &str, usize) -> (u16, Vec<u8>) + Send + 'static,
    ) -> (Target, Arc<Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let target = Target::resolve(&address, None, &transport::SystemResolver).unwrap();
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    if stream.read(&mut byte).unwrap_or(0) == 0 {
                        break;
                    }
                    head.push(byte[0]);
                }
                let head = String::from_utf8(head).unwrap();
                let mut words = head.split(' ');
                let (Some(method), Some(path)) = (words.next(), words.next()) else {
                    continue;
                };
                let kind = if path.ends_with("/check") {
                    "look"
                } else {
                    "fetch"
                };
                let before = {
                    let mut log = log.lock().unwrap();
                    log.push(kind.to_owned());
                    log.iter().filter(|k| *k == kind).count() - 1
                };
                let (status, body) = answer(method, path, before);
                let len = body.len();
                let range = match len {
                    0 => "bytes */0".to_owned(),
                    _ => format!("bytes 0-{}/{len}", len - 1),
                };
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {len}\r\nContent-Range: {range}\r\n\
                     Connection: close\r\n\r\n"
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        (target, seen)
    }

    /// Runs `rounds` rounds against a server whose file comes with `status` and the bytes
    /// `file` gives for the n-th time, and that says `look` when it is asked to look at it.
    /// Answers what it was asked, whether the last round wants another, and whether the file
    /// arrived.
    fn rounds(
        rounds: usize,
        file: impl Fn(usize) -> (u16, &'static [u8]) + Send + 'static,
        look: impl Fn(usize) -> (u16, &'static str) + Send + 'static,
    ) -> (String, bool, bool) {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(paigares_model::CoreRole::Device, dir.path()).unwrap();
        let hash = Hash::of(b"the file");
        let (target, seen) = server(move |method, _, n| {
            if method == "POST" {
                let (status, body) = look(n);
                (status, body.into())
            } else {
                let (status, body) = file(n);
                (status, body.to_vec())
            }
        });
        let mut worker = Worker {
            engine: Arc::downgrade(&core.engine),
            reach: Box::new(Counted {
                looked_up: Arc::default(),
            }),
            stop: Arc::default(),
            signal: Arc::default(),
            on_server: BTreeSet::new(),
            refused: BTreeSet::new(),
            suspect: BTreeSet::new(),
            twice: BTreeSet::new(),
        };
        let mut again = false;
        for _ in 0..rounds {
            again = worker.round(&[hash], &target, "token", false) == Round::Again;
        }
        let blobs = worker.with(|e| e.blob_sink()).unwrap().unwrap();
        let here = blobs.size(&hash).unwrap().is_some();
        let asked = seen.lock().unwrap().join(" ");
        (asked, again, here)
    }

    const GONE: &str = r#"{"stored":false,"offset":0}"#;
    const THERE: &str = r#"{"stored":true,"offset":0}"#;

    /// Issue 153: what a device does after wrong bytes, by what the server says of its copy.
    #[test]
    fn after_wrong_bytes_the_server_looks_at_its_copy() {
        let wrong = |_| (206, &b"xxx file"[..]);
        // Spoiled there: from now on it is a file the server lacks, asked for again.
        let missing = |n| {
            if n == 0 {
                (206, &b"xxx file"[..])
            } else {
                (404, &b""[..])
            }
        };
        assert_eq!(
            rounds(3, missing, |_| (200, GONE)),
            ("fetch look fetch fetch".into(), true, false)
        );
        // Good there: the bytes went wrong on the way, so the file is fetched once more.
        let once = |n| {
            if n == 0 {
                (206, &b"xxx file"[..])
            } else {
                (206, &b"the file"[..])
            }
        };
        assert_eq!(
            rounds(2, once, |_| (200, THERE)),
            ("fetch look fetch".into(), false, true)
        );
        // Wrong again: left alone until the next connection.
        assert_eq!(
            rounds(4, wrong, |_| (200, THERE)),
            ("fetch look fetch look".into(), false, false)
        );
        // The server is busy: asked again, without fetching the file again.
        let busy = |n| if n < 2 { (429, "{}") } else { (200, GONE) };
        assert_eq!(
            rounds(3, wrong, busy),
            ("fetch look look look".into(), true, false)
        );
        // A server that does not know the request: left alone, as before.
        assert_eq!(
            rounds(3, wrong, |_| (404, "{}")),
            ("fetch look".into(), false, false)
        );
    }

    /// A server that cannot read its file answers 500. Its look at the file makes it one the
    /// server lacks; after any other failure the device just tries again.
    #[test]
    fn a_file_the_server_fails_at_is_looked_at_too() {
        let fails = |n| {
            if n == 0 {
                (500, &b""[..])
            } else {
                (404, &b""[..])
            }
        };
        assert_eq!(
            rounds(2, fails, |_| (200, GONE)),
            ("fetch look fetch".into(), true, false)
        );
        let hiccup = |n| {
            if n < 2 {
                (500, &b""[..])
            } else {
                (206, &b"the file"[..])
            }
        };
        assert_eq!(
            rounds(3, hiccup, |_| (200, THERE)),
            ("fetch look fetch look fetch".into(), false, true)
        );
        assert_eq!(
            rounds(3, hiccup, |_| (404, "{}")),
            ("fetch look fetch look fetch".into(), false, true)
        );
    }
}
