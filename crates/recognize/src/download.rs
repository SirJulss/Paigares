//! Fetching model files: resumable, and accepted only when size and SHA-256 match the manifest
//! (architecture §8, "Model download").
//!
//! A file is written to `<models>/<entry id>/<file>.part` and renamed into place after its hash
//! was checked, so a file with its final name is always complete. An interrupted download
//! continues where it stopped: the part on disk is hashed again and the rest is requested with
//! an HTTP range.
//!
//! The bytes come from a [`Source`]. The one for Hugging Face, [`CurlSource`], runs the
//! system's `curl`: Test 3 needs downloads only from the command line, and a TLS stack in the
//! app is a decision for the download screen (ADR-0047). Whatever the source delivers, nothing
//! is used before the hash matches.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

use paigares_model::CancelToken;

use crate::manifest::{ModelEntry, ModelSpec};
use crate::sha256::Sha256;

/// Attempts per file before the download gives up; each continues where the last one stopped.
const ATTEMPTS: u32 = 5;
const CHUNK: usize = 1 << 16;

/// Why a download failed.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// The cancel token fired; the part stays on disk for the next try.
    #[error("the download was cancelled")]
    Cancelled,
    /// Reading from the source or writing to disk failed, also after retries.
    #[error("the download failed: {0}")]
    Io(String),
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

/// Where the bytes of a file come from.
pub trait Source {
    /// Opens the file at `url` from byte `offset` to its end.
    fn open(&mut self, url: &str, offset: u64) -> io::Result<Box<dyn Read + '_>>;
}

/// Progress of one file.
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

/// Hashes what is on disk, up to `limit` bytes.
fn hash_file(path: &Path, limit: u64, cancel: &CancelToken) -> Result<(Sha256, u64), FetchError> {
    let io_err = |e: io::Error| FetchError::Io(format!("{}: {e}", path.display()));
    let mut hash = Sha256::new();
    let mut file = File::open(path).map_err(io_err)?.take(limit);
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
    let io_err = |e: io::Error| FetchError::Io(format!("{}: {e}", dest.display()));
    create_private_dirs(dir).map_err(io_err)?;
    let part = dir.join(format!("{}.part", entry.file));
    let report = |done: u64, progress: &mut dyn FnMut(Progress<'_>)| {
        progress(Progress {
            id: &entry.id,
            done,
            total: entry.size,
        });
    };

    if fs::symlink_metadata(&dest).is_ok() {
        let (hash, len) = hash_file(&dest, entry.size + 1, cancel)?;
        if len == entry.size && hash.finish_hex() == entry.sha256 {
            report(entry.size, progress);
            return Ok(dest);
        }
        fs::remove_file(&dest).map_err(io_err)?;
    }

    let mut last_error = String::new();
    for _ in 0..ATTEMPTS {
        if cancel.is_cancelled() {
            return Err(FetchError::Cancelled);
        }
        // What is on disk already counts, if it is not longer than the file.
        let on_disk = fs::metadata(&part).map_or(0, |m| m.len());
        if on_disk > entry.size {
            fs::remove_file(&part).map_err(io_err)?;
        }
        let (mut hash, mut done) = match fs::metadata(&part) {
            Ok(_) => hash_file(&part, entry.size, cancel)?,
            Err(_) => (Sha256::new(), 0),
        };
        report(done, progress);
        if done < entry.size {
            let mut out = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&part)
                .map_err(io_err)?;
            match copy(
                source, &entry.url, &mut out, &mut hash, &mut done, entry, cancel, progress,
            ) {
                Ok(()) => {}
                Err(FetchError::Io(e)) => {
                    last_error = e;
                    let _ = out.sync_all();
                    continue;
                }
                Err(e) => return Err(e),
            }
            out.sync_all().map_err(io_err)?;
        }
        if done != entry.size {
            last_error = format!("got {done} of {} bytes", entry.size);
            continue;
        }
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
        // make the rename durable where a directory can be synced
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
        return Ok(dest);
    }
    Err(FetchError::Io(last_error))
}

#[allow(clippy::too_many_arguments)]
fn copy(
    source: &mut dyn Source,
    url: &str,
    out: &mut File,
    hash: &mut Sha256,
    done: &mut u64,
    entry: &ModelEntry,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(Progress<'_>),
) -> Result<(), FetchError> {
    let io_err = |e: io::Error| FetchError::Io(e.to_string());
    let mut input = source.open(url, *done).map_err(io_err)?;
    let mut buf = vec![0u8; CHUNK];
    let mut since_report = 0usize;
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
        out.write_all(&buf[..n]).map_err(io_err)?;
        hash.update(&buf[..n]);
        *done += n as u64;
        since_report += n;
        if since_report >= 8 << 20 {
            since_report = 0;
            progress(Progress {
                id: &entry.id,
                done: *done,
                total: entry.size,
            });
        }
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

/// Downloads with the system's `curl`: HTTPS only, also after redirects, with the system's
/// certificates and proxy settings.
#[derive(Default)]
pub struct CurlSource {
    child: Option<Child>,
}

struct CurlBody<'a> {
    stdout: ChildStdout,
    child: &'a mut Option<Child>,
}

impl Read for CurlBody<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.stdout.read(buf)?;
        if n == 0
            && let Some(mut child) = self.child.take()
        {
            let status = child.wait()?;
            if !status.success() {
                return Err(io::Error::other(format!("curl failed ({status})")));
            }
        }
        Ok(n)
    }
}

impl Source for CurlSource {
    fn open(&mut self, url: &str, offset: u64) -> io::Result<Box<dyn Read + '_>> {
        self.stop();
        if !url.starts_with("https://") {
            return Err(io::Error::other("only https addresses are downloaded"));
        }
        let mut child = Command::new("curl")
            .args(curl_args(url, offset))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| io::Error::other(format!("curl could not be started: {e}")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("curl has no output"))?;
        self.child = Some(child);
        Ok(Box::new(CurlBody {
            stdout,
            child: &mut self.child,
        }))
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

impl CurlSource {
    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for CurlSource {
    fn drop(&mut self) {
        self.stop();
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

    #[test]
    fn curl_is_only_asked_for_https() {
        let mut curl = CurlSource::default();
        assert!(curl.open("http://huggingface.co/x", 0).is_err());
        assert!(curl.open("file:///etc/passwd", 0).is_err());
    }
}
