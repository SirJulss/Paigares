//! Fetching model files: resumable, and accepted only when size and SHA-256 match the manifest
//! (architecture §8, "Model download").
//!
//! A file is written to `<models>/<entry id>/<file>.part` and renamed into place after its hash
//! was checked, so a file with its final name is always complete. An interrupted download
//! continues where it stopped: the part on disk is hashed again and the rest is requested with
//! an HTTP range. Whoever writes a part holds a lock on it, so the app and the command line never
//! write the same one at once.
//!
//! The bytes come from a [`Source`]. The one for Hugging Face, [`CurlSource`], runs the
//! system's `curl`, at the command line (`paigares models fetch`) and in the app
//! (`reader.download`), so the app needs no TLS stack for public hosts (ADR-0047). Whatever the
//! source delivers, nothing is used before the hash matches.
//!
//! The cancel token is looked at between two reads. A read that waits for a stalled connection
//! ends when the source is stopped ([`Source::stopper`]): whoever cancels from another thread
//! sets the token first and then calls the stopper.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use paigares_model::CancelToken;

use crate::manifest::{ModelEntry, ModelSpec};
use crate::sha256::Sha256;

/// Attempts in a row before the download gives up; each continues where the last one stopped,
/// and one that brought bytes starts the count again.
const ATTEMPTS: u32 = 5;
const CHUNK: usize = 1 << 16;
/// The part is written through to the disk after this many bytes. Left to the system, hundreds
/// of megabytes would wait in memory, and saving a stroke, which waits for its own bytes to be
/// on the disk, would wait for them too.
const SYNC: usize = 8 << 20;

/// Why a download failed.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// The cancel token fired; the part stays on disk for the next try.
    #[error("the download was cancelled")]
    Cancelled,
    /// Reading from the source failed, also after retries. The part stays on disk.
    #[error("the download failed: {0}")]
    Io(String),
    /// There is no space left on the disk. The part stays.
    #[error("there is no space left: {0}")]
    Full(String),
    /// Reading or writing the file on the disk failed. What is there stays.
    #[error("the file could not be written: {0}")]
    Disk(String),
    /// Another process is downloading the same file.
    #[error("{0} is being downloaded already")]
    Busy(String),
    /// The file is complete but is not the one the manifest pins. It was deleted.
    #[error("{file}: the SHA-256 is {got}, the manifest says {want}")]
    Hash {
        /// The file name.
        file: String,
        /// What was downloaded.
        got: String,
        /// What the manifest says.
        want: String,
    },
}

impl FetchError {
    fn disk(path: &Path, e: &io::Error) -> FetchError {
        let what = format!("{}: {e}", path.display());
        match e.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => FetchError::Full(what),
            _ => FetchError::Disk(what),
        }
    }
}

/// Ends the open download of a [`Source`] from another thread.
pub type Stopper = Arc<dyn Fn() + Send + Sync>;

/// Where the bytes of a file come from.
pub trait Source {
    /// Opens the file at `url` from byte `offset` to its end.
    fn open(&mut self, url: &str, offset: u64) -> io::Result<Box<dyn Read + '_>>;

    /// What ends a read that waits for bytes, for good: the source opens nothing after it. A
    /// source whose reads never wait needs none.
    fn stopper(&self) -> Stopper {
        Arc::new(|| {})
    }

    /// How long to wait before the attempt that follows `failed` failed ones.
    fn rest_after(&self, _failed: u32) -> Duration {
        Duration::ZERO
    }
}

/// Progress of one file, after every read. Whoever shows it says how often.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress<'a> {
    /// The manifest id of the file.
    pub id: &'a str,
    /// Bytes on disk and hashed.
    pub done: u64,
    /// Bytes of the whole file.
    pub total: u64,
}

/// The directory of the model files inside a data directory.
pub fn models_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("models")
}

/// Where a manifest entry is stored.
pub fn file_path(models_dir: &Path, entry: &ModelEntry) -> PathBuf {
    models_dir.join(&entry.id).join(&entry.file)
}

/// Whether both files of a model are in place with the right size. The hash was checked when
/// they were renamed into place.
pub fn installed(models_dir: &Path, spec: &ModelSpec<'_>) -> bool {
    spec.files().iter().all(|entry| {
        fs::metadata(file_path(models_dir, entry))
            .is_ok_and(|m| m.is_file() && m.len() == entry.size)
    })
}

/// The bytes of a model that are in `models_dir` already: finished files and parts. Nothing is
/// read, only sizes are looked at.
pub fn on_disk(models_dir: &Path, spec: &ModelSpec<'_>) -> u64 {
    spec.files()
        .iter()
        .map(|entry| {
            let dest = file_path(models_dir, entry);
            let len = |path: &Path| fs::metadata(path).map_or(0, |m| m.len());
            len(&dest).max(len(&part_path(&dest))).min(entry.size)
        })
        .sum()
}

/// Where a file is written to until its hash was checked.
fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    dest.with_file_name(name)
}

/// Hashes what is on disk, up to `limit` bytes. `file` is open at its start; `path` names it in
/// an error.
fn hash_file(
    file: &File,
    path: &Path,
    limit: u64,
    cancel: &CancelToken,
) -> Result<(Sha256, u64), FetchError> {
    let io_err = |e: io::Error| FetchError::disk(path, &e);
    let mut hash = Sha256::new();
    let mut file = file.take(limit);
    let mut buf = vec![0u8; CHUNK];
    let mut done = 0u64;
    loop {
        if cancel.is_cancelled() {
            return Err(FetchError::Cancelled);
        }
        let n = file.read(&mut buf).map_err(io_err)?;
        if n == 0 {
            return Ok((hash, done));
        }
        hash.update(&buf[..n]);
        done += n as u64;
    }
}

/// Whether the file is in place and is the one the manifest pins. A wrong one is deleted.
fn in_place(dest: &Path, entry: &ModelEntry, cancel: &CancelToken) -> Result<bool, FetchError> {
    let io_err = |e: io::Error| FetchError::disk(dest, &e);
    if fs::symlink_metadata(dest).is_err() {
        return Ok(false);
    }
    let file = File::open(dest).map_err(io_err)?;
    let (hash, len) = hash_file(&file, dest, entry.size + 1, cancel)?;
    drop(file);
    if len == entry.size && hash.finish_hex() == entry.sha256 {
        return Ok(true);
    }
    fs::remove_file(dest).map_err(io_err)?;
    Ok(false)
}

/// Makes sure one file of the manifest is in `models_dir`, downloading what is missing.
/// Returns its path. A file already in place is hashed again and replaced if it is wrong.
pub fn fetch_file(
    entry: &ModelEntry,
    models_dir: &Path,
    source: &mut dyn Source,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(Progress<'_>),
) -> Result<PathBuf, FetchError> {
    let dest = file_path(models_dir, entry);
    let dir = dest.parent().unwrap_or(models_dir);
    let part = part_path(&dest);
    let io_err = |e: io::Error| FetchError::disk(&dest, &e);
    create_private_dirs(dir).map_err(io_err)?;
    let report = |done: u64, progress: &mut dyn FnMut(Progress<'_>)| {
        progress(Progress {
            id: &entry.id,
            done,
            total: entry.size,
        });
    };

    if in_place(&dest, entry, cancel)? {
        report(entry.size, progress);
        return Ok(dest);
    }

    let mut out = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&part)
        .map_err(io_err)?;
    // Two writers would mix their bytes, and the hash would throw all of them away. The lock
    // ends with the file handle, also when the process is killed. A disk that knows no locks
    // is used without one.
    if let Err(TryLockError::WouldBlock) = out.try_lock() {
        return Err(FetchError::Busy(entry.file.clone()));
    }
    // Another process finished the file since the look above: look again, without the lock,
    // which on Windows would keep this process from reading the file too.
    if fs::symlink_metadata(&dest).is_ok() {
        if out.metadata().is_ok_and(|m| m.len() == 0) {
            let _ = fs::remove_file(&part);
        }
        drop(out);
        return fetch_file(entry, models_dir, source, cancel, progress);
    }
    // What is on disk already counts, if it is not longer than the file.
    if out.metadata().map_err(io_err)?.len() > entry.size {
        out.set_len(0).map_err(io_err)?;
    }
    // Reading it leaves the handle at its end, where the rest goes.
    let (mut hash, mut done) = hash_file(&out, &part, entry.size, cancel)?;
    report(done, progress);
    let mut failed = 0;
    while done < entry.size {
        rest(source.rest_after(failed), cancel)?;
        let before = done;
        let ended = copy(
            source, &part, &mut out, &mut hash, &mut done, entry, cancel, progress,
        );
        // Before anything that takes its time: whoever cancels waits for this thread.
        if cancel.is_cancelled() {
            return Err(FetchError::Cancelled);
        }
        let why = match ended {
            Ok(()) => format!("got {done} of {} bytes", entry.size),
            Err(FetchError::Io(e)) => e,
            Err(e) => return Err(e),
        };
        failed = if done > before { 1 } else { failed + 1 };
        if done < entry.size && failed >= ATTEMPTS {
            let _ = out.sync_all();
            return Err(FetchError::Io(why));
        }
    }
    out.sync_all().map_err(io_err)?;
    // The lock stays until the file has its name: nobody else takes the part up meanwhile.
    let got = hash.finish_hex();
    if got != entry.sha256 {
        let _ = fs::remove_file(&part);
        return Err(FetchError::Hash {
            file: entry.file.clone(),
            got,
            want: entry.sha256.clone(),
        });
    }
    fs::rename(&part, &dest).map_err(io_err)?;
    drop(out);
    // make the rename durable where a directory can be synced
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(dest)
}

/// Waits, but no longer than the token.
fn rest(time: Duration, cancel: &CancelToken) -> Result<(), FetchError> {
    let until = Instant::now() + time;
    loop {
        if cancel.is_cancelled() {
            return Err(FetchError::Cancelled);
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(Duration::from_millis(50)));
    }
}

#[allow(clippy::too_many_arguments)]
fn copy(
    source: &mut dyn Source,
    part: &Path,
    out: &mut File,
    hash: &mut Sha256,
    done: &mut u64,
    entry: &ModelEntry,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(Progress<'_>),
) -> Result<(), FetchError> {
    let io_err = |e: io::Error| FetchError::Io(e.to_string());
    let mut input = source.open(&entry.url, *done).map_err(io_err)?;
    let mut buf = vec![0u8; CHUNK];
    let mut since_sync = 0usize;
    loop {
        if cancel.is_cancelled() {
            return Err(FetchError::Cancelled);
        }
        // never more than the file's size: a source that ignores the offset cannot fill the disk
        let room = usize::try_from(entry.size - *done)
            .unwrap_or(usize::MAX)
            .min(CHUNK);
        if room == 0 {
            return Ok(());
        }
        let n = input.read(&mut buf[..room]).map_err(io_err)?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&buf[..n])
            .map_err(|e| FetchError::disk(part, &e))?;
        hash.update(&buf[..n]);
        *done += n as u64;
        since_sync += n;
        if since_sync >= SYNC {
            since_sync = 0;
            out.sync_data().map_err(|e| FetchError::disk(part, &e))?;
        }
        progress(Progress {
            id: &entry.id,
            done: *done,
            total: entry.size,
        });
    }
}

/// Makes sure the weights and the projector of a model are in `models_dir`.
pub fn fetch_model(
    spec: &ModelSpec<'_>,
    models_dir: &Path,
    source: &mut dyn Source,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(Progress<'_>),
) -> Result<(), FetchError> {
    for entry in spec.files() {
        fetch_file(entry, models_dir, source, cancel, progress)?;
    }
    Ok(())
}

/// Finds the system's `curl` on the `PATH`. Phones have none that an app may count on, and they
/// read through the home server (ADR-0012), so on Android the answer is `None`.
pub fn find_curl() -> Option<PathBuf> {
    if cfg!(target_os = "android") {
        return None;
    }
    let exe = if cfg!(windows) { "curl.exe" } else { "curl" };
    crate::supervisor::find_on_path(exe)
}

/// Downloads with the system's `curl`: HTTPS only, also after redirects, with the system's
/// certificates and proxy settings.
#[derive(Default)]
pub struct CurlSource {
    curl: Arc<Mutex<Curl>>,
}

/// The process that runs, shared with whoever may stop it.
#[derive(Default)]
struct Curl {
    child: Option<Child>,
    /// [`Source::stopper`] was called: nothing is started any more.
    stopped: bool,
}

impl Curl {
    fn kill(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn lock(curl: &Mutex<Curl>) -> MutexGuard<'_, Curl> {
    curl.lock().unwrap_or_else(|e| e.into_inner())
}

struct CurlBody {
    stdout: ChildStdout,
    curl: Arc<Mutex<Curl>>,
}

impl Read for CurlBody {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // Without the lock: a read may wait a long while, and the stopper ends it.
        let n = self.stdout.read(buf)?;
        if n == 0 {
            let child = lock(&self.curl).child.take();
            if let Some(mut child) = child {
                let status = child.wait()?;
                if !status.success() {
                    return Err(io::Error::other(format!("curl failed ({status})")));
                }
            }
        }
        Ok(n)
    }
}

impl Source for CurlSource {
    fn open(&mut self, url: &str, offset: u64) -> io::Result<Box<dyn Read + '_>> {
        let mut curl = lock(&self.curl);
        curl.kill();
        if !url.starts_with("https://") {
            return Err(io::Error::other("only https addresses are downloaded"));
        }
        if curl.stopped {
            return Err(io::Error::other("the download was stopped"));
        }
        let program = find_curl().ok_or_else(|| io::Error::other("there is no curl"))?;
        let mut command = Command::new(program);
        command
            .args(curl_args(url, offset))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        #[cfg(windows)]
        {
            // The app has no console, and curl must not open one.
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command
            .spawn()
            .map_err(|e| io::Error::other(format!("curl could not be started: {e}")))?;
        let stdout = child.stdout.take();
        curl.child = Some(child);
        Ok(Box::new(CurlBody {
            stdout: stdout.ok_or_else(|| io::Error::other("curl has no output"))?,
            curl: self.curl.clone(),
        }))
    }

    fn stopper(&self) -> Stopper {
        let curl = self.curl.clone();
        Arc::new(move || {
            let mut curl = lock(&curl);
            curl.stopped = true;
            curl.kill();
        })
    }

    /// 1, 2, 4 and 8 seconds: a network that went away for a moment is back by then.
    fn rest_after(&self, failed: u32) -> Duration {
        match failed {
            0 => Duration::ZERO,
            n => Duration::from_secs(1 << (n - 1).min(3)),
        }
    }
}

/// curl's arguments. `-q` comes first: it keeps a `~/.curlrc` out, whose options could add
/// bytes to the output that is hashed (`-w`, `-i`) or send it elsewhere (`-o`).
fn curl_args(url: &str, offset: u64) -> Vec<String> {
    let fixed = [
        "-q",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-redirs",
        "5",
        "--connect-timeout",
        "30",
        "--speed-limit",
        "1024",
        "--speed-time",
        "60",
        "--range",
    ];
    let mut args: Vec<String> = fixed.iter().map(|a| a.to_string()).collect();
    args.extend([format!("{offset}-"), "--".to_string(), url.to_string()]);
    args
}

/// Creates a directory and its missing parents for this user only (unix): a data folder that
/// the first download creates must not be open to other users.
fn create_private_dirs(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    fs::create_dir_all(dir)
}

impl Drop for CurlSource {
    fn drop(&mut self) {
        lock(&self.curl).kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Role, manifest};
    use crate::sha256::sha256_hex;

    /// Serves `data` and can break after a number of bytes, ignore the offset, or serve other
    /// bytes.
    struct Fake {
        data: Vec<u8>,
        /// Bytes per open before the stream breaks; 0 for no break.
        break_after: usize,
        ignore_offset: bool,
        opens: Vec<u64>,
    }

    struct Broken<'a>(&'a [u8], usize, bool);

    impl Read for Broken<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.2 && self.1 == 0 {
                return Err(io::Error::other("connection reset"));
            }
            let mut n = buf.len().min(self.0.len()).min(7);
            if self.2 {
                n = n.min(self.1);
                self.1 -= n;
            }
            buf[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    impl Source for Fake {
        fn open(&mut self, _url: &str, offset: u64) -> io::Result<Box<dyn Read + '_>> {
            self.opens.push(offset);
            let from = if self.ignore_offset {
                0
            } else {
                offset as usize
            };
            Ok(Box::new(Broken(
                &self.data[from.min(self.data.len())..],
                self.break_after,
                self.break_after > 0,
            )))
        }
    }

    fn entry(data: &[u8]) -> ModelEntry {
        ModelEntry {
            id: "tiny".into(),
            role: Role::Projector,
            tier: None,
            rank: None,
            projector: None,
            prompts: None,
            few_shot_k: None,
            llama_args: None,
            file: "tiny.gguf".into(),
            url: "https://huggingface.co/a/b/resolve/c/tiny.gguf".into(),
            sha256: sha256_hex(data),
            size: data.len() as u64,
            licence: "MIT".into(),
            nc_trained: false,
            hf_revision: "c".into(),
        }
    }

    fn data() -> Vec<u8> {
        (0..100u32).map(|i| (i * 31 % 251) as u8).collect()
    }

    fn fetch(entry: &ModelEntry, dir: &Path, fake: &mut Fake) -> Result<PathBuf, FetchError> {
        fetch_file(entry, dir, fake, &CancelToken::new(), &mut |_| {})
    }

    #[test]
    fn a_file_arrives_checked_and_under_its_final_name() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        let mut fake = Fake {
            data: data.clone(),
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let mut seen = Vec::new();
        let path = fetch_file(
            &entry,
            dir.path(),
            &mut fake,
            &CancelToken::new(),
            &mut |p| {
                seen.push((p.done, p.total));
            },
        )
        .unwrap();
        assert_eq!(path, dir.path().join("tiny/tiny.gguf"));
        assert_eq!(fs::read(&path).unwrap(), data);
        assert!(!dir.path().join("tiny/tiny.gguf.part").exists());
        assert_eq!(seen.first(), Some(&(0, 100)));
        // a second call downloads nothing
        fetch(&entry, dir.path(), &mut fake).unwrap();
        assert_eq!(fake.opens, [0]);
    }

    #[test]
    fn a_broken_download_resumes_where_it_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        let mut fake = Fake {
            data: data.clone(),
            break_after: 30,
            ignore_offset: false,
            opens: vec![],
        };
        let path = fetch(&entry, dir.path(), &mut fake).unwrap();
        assert_eq!(fs::read(path).unwrap(), data);
        assert_eq!(
            fake.opens,
            [0, 30, 60, 90],
            "each attempt asks for the rest only"
        );
    }

    /// Regression (issue 111): the app and `paigares models fetch` side by side appended to
    /// the same part, and the hash threw both downloads away.
    #[test]
    fn a_part_somebody_else_writes_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        fs::create_dir_all(dir.path().join("tiny")).unwrap();
        let part = dir.path().join("tiny/tiny.gguf.part");
        fs::write(&part, &data[..40]).unwrap();
        let other = OpenOptions::new().write(true).open(&part).unwrap();
        other.lock().unwrap();
        let mut fake = Fake {
            data: data.clone(),
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let busy = fetch(&entry, dir.path(), &mut fake).unwrap_err();
        assert!(matches!(busy, FetchError::Busy(_)), "{busy}");
        assert!(fake.opens.is_empty(), "nothing was asked for");
        drop(other);
        assert_eq!(fs::read(&part).unwrap(), &data[..40]);
        // The other one ended early: its part is continued.
        let path = fetch(&entry, dir.path(), &mut fake).unwrap();
        assert_eq!(fs::read(path).unwrap(), data);
        assert_eq!(fake.opens, [40]);
    }

    /// Two programs that start together load the file once. Whoever comes too late is told so,
    /// or finds the file in place.
    #[test]
    fn two_downloads_at_once_load_the_file_once() {
        let data = data();
        let entry = entry(&data);
        for _ in 0..50 {
            let dir = tempfile::tempdir().unwrap();
            let one = || {
                let mut fake = Fake {
                    data: data.clone(),
                    break_after: 0,
                    ignore_offset: false,
                    opens: vec![],
                };
                let done = fetch(&entry, dir.path(), &mut fake);
                (done, fake.opens.len())
            };
            let (a, b) = std::thread::scope(|s| {
                let other = s.spawn(one);
                (one(), other.join().unwrap())
            });
            assert_eq!(a.1 + b.1, 1, "{:?} {:?}", a.0, b.0);
            for (done, _) in [&a, &b] {
                assert!(matches!(done, Ok(_) | Err(FetchError::Busy(_))), "{done:?}");
            }
            assert_eq!(fs::read(file_path(dir.path(), &entry)).unwrap(), data);
            assert!(!dir.path().join("tiny/tiny.gguf.part").exists());
        }
    }

    #[test]
    fn a_part_left_by_an_earlier_run_is_continued() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        fs::create_dir_all(dir.path().join("tiny")).unwrap();
        fs::write(dir.path().join("tiny/tiny.gguf.part"), &data[..40]).unwrap();
        let mut fake = Fake {
            data: data.clone(),
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let path = fetch(&entry, dir.path(), &mut fake).unwrap();
        assert_eq!(fs::read(path).unwrap(), data);
        assert_eq!(fake.opens, [40]);
    }

    #[test]
    fn wrong_bytes_are_refused_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        let mut other = data.clone();
        other[50] ^= 1;
        let mut fake = Fake {
            data: other,
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let err = fetch(&entry, dir.path(), &mut fake).unwrap_err();
        assert!(matches!(err, FetchError::Hash { .. }), "{err}");
        assert!(!dir.path().join("tiny/tiny.gguf").exists());
        assert!(!dir.path().join("tiny/tiny.gguf.part").exists());

        // a part that was tampered with fails the same way instead of being trusted
        fs::write(dir.path().join("tiny/tiny.gguf.part"), [9u8; 40]).unwrap();
        let mut fake = Fake {
            data: data.clone(),
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        assert!(matches!(
            fetch(&entry, dir.path(), &mut fake),
            Err(FetchError::Hash { .. })
        ));
        // and the next run starts clean
        let path = fetch(&entry, dir.path(), &mut fake).unwrap();
        assert_eq!(fs::read(path).unwrap(), data);
    }

    #[test]
    fn a_wrong_file_in_place_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        fs::create_dir_all(dir.path().join("tiny")).unwrap();
        fs::write(dir.path().join("tiny/tiny.gguf"), b"something else").unwrap();
        let mut fake = Fake {
            data: data.clone(),
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let path = fetch(&entry, dir.path(), &mut fake).unwrap();
        assert_eq!(fs::read(path).unwrap(), data);
    }

    /// A source that ignores the offset or sends too much never writes past the file's size.
    #[test]
    fn a_source_cannot_overfill_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        fs::create_dir_all(dir.path().join("tiny")).unwrap();
        fs::write(dir.path().join("tiny/tiny.gguf.part"), &data[..40]).unwrap();
        let mut long = data.clone();
        long.extend_from_slice(&[7u8; 500]);
        let mut fake = Fake {
            data: long,
            break_after: 0,
            ignore_offset: true,
            opens: vec![],
        };
        let err = fetch(&entry, dir.path(), &mut fake).unwrap_err();
        assert!(matches!(err, FetchError::Hash { .. }), "{err}");
        assert!(!dir.path().join("tiny/tiny.gguf.part").exists());
    }

    #[test]
    fn a_short_source_fails_after_its_attempts_and_keeps_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        let mut fake = Fake {
            data: data[..60].to_vec(),
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let err = fetch(&entry, dir.path(), &mut fake).unwrap_err();
        assert!(
            matches!(err, FetchError::Io(ref m) if m.contains("60 of 100")),
            "{err}"
        );
        assert_eq!(fake.opens.len(), ATTEMPTS as usize);
        assert_eq!(
            fs::read(dir.path().join("tiny/tiny.gguf.part")).unwrap(),
            &data[..60]
        );
    }

    #[test]
    fn cancel_stops_and_keeps_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        let cancel = CancelToken::new();
        cancel.cancel();
        let mut fake = Fake {
            data,
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let err = fetch_file(&entry, dir.path(), &mut fake, &cancel, &mut |_| {}).unwrap_err();
        assert!(matches!(err, FetchError::Cancelled));
        assert!(fake.opens.is_empty());
    }

    #[test]
    fn installed_means_both_files_with_their_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let real = manifest().default_reader();
        let (weights, mut projector) = (entry(&[1u8; 30]), entry(&[2u8; 20]));
        projector.id = "tiny-mmproj".into();
        let spec = ModelSpec {
            model: &weights,
            projector: &projector,
            prompts: real.prompts,
            runtime: real.runtime,
        };
        assert!(!installed(dir.path(), &spec));
        for (entry, len) in [(&weights, 30), (&projector, 19)] {
            let path = file_path(dir.path(), entry);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![0u8; len]).unwrap();
        }
        assert!(
            !installed(dir.path(), &spec),
            "the projector is one byte short"
        );
        fs::write(file_path(dir.path(), &projector), [0u8; 20]).unwrap();
        assert!(installed(dir.path(), &spec));
        assert_eq!(models_dir(Path::new("/data")), Path::new("/data/models"));
    }

    #[test]
    fn curl_ignores_the_user_s_curlrc() {
        let args = curl_args("https://huggingface.co/x", 40);
        assert_eq!(args[0], "-q", "-q only counts as the first argument");
        assert_eq!(
            &args[args.len() - 4..],
            ["--range", "40-", "--", "https://huggingface.co/x"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_data_folder_created_by_a_download_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("data");
        let bytes = data();
        let entry = entry(&bytes);
        let mut fake = Fake {
            data: bytes,
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        fetch(&entry, &models_dir(&folder), &mut fake).unwrap();
        for d in [
            folder.clone(),
            folder.join("models"),
            folder.join("models/tiny"),
        ] {
            let mode = fs::metadata(&d).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "{}", d.display());
        }
    }

    /// Closing the app while the connection stalls: the read that waits for bytes ends at once,
    /// the process is gone, and nothing is started any more.
    #[cfg(unix)]
    #[test]
    fn stopping_ends_a_read_that_waits() {
        let mut source = CurlSource::default();
        let mut child = Command::new("sleep")
            .arg("60")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        lock(&source.curl).child = Some(child);
        let mut body = CurlBody {
            stdout,
            curl: source.curl.clone(),
        };
        let stop = source.stopper();
        let t0 = Instant::now();
        let waiting = std::thread::spawn(move || body.read(&mut [0; 8]));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiting.is_finished());
        stop();
        assert_eq!(waiting.join().unwrap().unwrap(), 0);
        assert!(t0.elapsed() < Duration::from_secs(10));
        assert!(lock(&source.curl).child.is_none());
        assert!(source.open("https://huggingface.co/x", 0).is_err());
    }

    /// A connection that breaks again and again but brings something each time gets there; the
    /// attempts that count are those in a row that bring nothing.
    #[test]
    fn an_attempt_that_brought_bytes_does_not_count_against_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let entry = entry(&data);
        let mut fake = Fake {
            data: data.clone(),
            break_after: 9,
            ignore_offset: false,
            opens: vec![],
        };
        let path = fetch(&entry, dir.path(), &mut fake).unwrap();
        assert_eq!(fs::read(path).unwrap(), data);
        assert_eq!(fake.opens.len(), 12, "{:?}", fake.opens);
        assert_eq!(CurlSource::default().rest_after(0), Duration::ZERO);
        assert_eq!(CurlSource::default().rest_after(9), Duration::from_secs(8));
    }

    /// A disk that is full is not a network that is away: no second attempt, and its own error.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_full_disk_is_told_apart() {
        let full = File::options().write(true).open("/dev/full").unwrap();
        let (mut out, mut hash, mut done) = (full, Sha256::new(), 0);
        let data = data();
        let mut fake = Fake {
            data: data.clone(),
            break_after: 0,
            ignore_offset: false,
            opens: vec![],
        };
        let e = copy(
            &mut fake,
            Path::new("tiny.gguf.part"),
            &mut out,
            &mut hash,
            &mut done,
            &entry(&data),
            &CancelToken::new(),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(e, FetchError::Full(_)), "{e}");
        assert_eq!(done, 0);
    }

    #[test]
    fn what_is_on_the_disk_counts_without_reading_it() {
        let dir = tempfile::tempdir().unwrap();
        let real = manifest().default_reader();
        let (weights, mut projector) = (entry(&[1u8; 30]), entry(&[2u8; 20]));
        projector.id = "tiny-mmproj".into();
        let spec = ModelSpec {
            model: &weights,
            projector: &projector,
            prompts: real.prompts,
            runtime: real.runtime,
        };
        assert_eq!(on_disk(dir.path(), &spec), 0);
        for (entry, name, len) in [
            (&weights, "tiny.gguf", 30),
            (&projector, "tiny.gguf.part", 7),
        ] {
            let path = dir.path().join(&entry.id).join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![0u8; len]).unwrap();
        }
        assert_eq!(on_disk(dir.path(), &spec), 37);
    }

    #[test]
    fn curl_is_only_asked_for_https() {
        let mut curl = CurlSource::default();
        assert!(curl.open("http://huggingface.co/x", 0).is_err());
        assert!(curl.open("file:///etc/passwd", 0).is_err());
    }
}
