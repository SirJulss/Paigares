//! Blobs on disk under their BLAKE3 hash: `blobs/<first two hex digits>/<64 hex digits>`.
//! A write goes to `.tmp/`, is hashed while streaming, synced, then renamed into place, so a blob
//! file is always complete and matches its name.
//!
//! Like the rest of the data folder, blobs are the owner's alone: on Unix every directory is
//! created with mode 0700 and every file with 0600.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use paigares_model::Hash;

use crate::{BlobMeta, BlobState, BlobStore, ReadSeek, StoreError};

/// Blobs in a directory.
#[derive(Debug)]
pub struct FsBlobStore {
    root: PathBuf,
    tmp_counter: AtomicU64,
    /// Held while a partial file is measured and written or finished, so that two requests
    /// with the same piece cannot both find it missing, and the caps hold. Held as well while
    /// a finished file is put in its place.
    parts: Mutex<()>,
    /// Blobs whose file [`FsBlobStore::check`] found spoiled. They count as missing until a
    /// good copy replaces the file. Not kept over a restart: the next check finds them again.
    spoiled: Mutex<BTreeSet<Hash>>,
}

/// A file in `.tmp/` that nobody wrote to for this long belongs to no running copy.
const TMP_AGE_MAX: Duration = Duration::from_secs(60 * 60);

/// What a device may leave unfinished, checked with the piece that would go over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartCaps {
    /// Most partial files of one owner.
    pub files: usize,
    /// Most bytes of them together.
    pub bytes: u64,
}

/// What became of a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appended {
    /// The partial file is this long now. When that is not the piece's end, nothing was
    /// written: the piece did not start where the file ends.
    Len(u64),
    /// The owner's caps do not allow it.
    OverCaps,
}

impl FsBlobStore {
    /// Uses (and creates) `root` for blobs.
    pub fn open(root: impl Into<PathBuf>) -> io::Result<FsBlobStore> {
        let root = root.into();
        let tmp = root.join(".tmp");
        create_private_dir(&tmp)?;
        // What a copy that was killed left behind. A copy that still runs writes to its file
        // all the time, so an old one has no writer, in this process or another.
        for entry in fs::read_dir(&tmp)?.flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|at| at.elapsed().ok())
                .is_some_and(|age| age >= TMP_AGE_MAX);
            if old {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(FsBlobStore {
            root,
            tmp_counter: AtomicU64::new(0),
            parts: Mutex::new(()),
            spoiled: Mutex::new(BTreeSet::new()),
        })
    }

    /// The path of a blob.
    pub fn path(&self, hash: &Hash) -> PathBuf {
        let hex = hash.to_string();
        self.root.join(&hex[..2]).join(hex)
    }

    fn tmp_path(&self) -> PathBuf {
        let n = self.tmp_counter.fetch_add(1, Ordering::Relaxed);
        self.root
            .join(".tmp")
            .join(format!("{}-{n}", std::process::id()))
    }
}

/// Half-transferred blobs: `.part/<owner>/<64 hex digits>`, one file per owner and hash, grown
/// piece by piece and turned into a blob only when its bytes match its name. An owner is who
/// brings the pieces: a device id on the server, `download` on a device. Its name is used as a
/// directory name, so it must be made of letters, digits, `-` and `_`.
impl FsBlobStore {
    fn part_dir(&self, owner: &str) -> Result<PathBuf, StoreError> {
        let plain = !owner.is_empty()
            && owner.len() <= 64
            && owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !plain {
            return Err(
                io::Error::new(io::ErrorKind::InvalidInput, "owner of a partial blob").into(),
            );
        }
        Ok(self.root.join(".part").join(owner))
    }

    /// How many bytes of `hash` the owner has brought so far.
    pub fn part_len(&self, owner: &str, hash: &Hash) -> Result<u64, StoreError> {
        match fs::metadata(self.part_dir(owner)?.join(hash.to_string())) {
            Ok(m) => Ok(m.len()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(e) => Err(e.into()),
        }
    }

    /// Appends `bytes` at `offset`, which must be where the partial file ends. With another
    /// offset nothing is written and the length says where to go on. Nothing is written
    /// either when the piece would leave less than [`DISK_RESERVE`](crate::DISK_RESERVE) free
    /// on the disk ([`StoreError::NoRoom`]), or take the owner over `caps`.
    pub fn part_append(
        &self,
        owner: &str,
        hash: &Hash,
        offset: u64,
        bytes: &[u8],
        caps: Option<PartCaps>,
    ) -> Result<Appended, StoreError> {
        let dir = self.part_dir(owner)?;
        let _one = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        let have = self.part_len(owner, hash)?;
        if have != offset {
            return Ok(Appended::Len(have));
        }
        if let Some(caps) = caps {
            let (files, size) = self.part_usage(owner)?;
            let starts = !dir.join(hash.to_string()).exists();
            if (starts && files >= caps.files) || size + bytes.len() as u64 > caps.bytes {
                return Ok(Appended::OverCaps);
            }
        }
        if let Some(free) = crate::free_space(&self.root)
            && free < (bytes.len() as u64).saturating_add(crate::DISK_RESERVE)
        {
            return Err(StoreError::NoRoom { free });
        }
        create_private_dir(&dir)?;
        let mut options = fs::OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(dir.join(hash.to_string()))?;
        file.write_all(bytes)?;
        file.sync_data()?;
        Ok(Appended::Len(have + bytes.len() as u64))
    }

    /// Ends a partial file: when its bytes hash to `hash` it becomes that blob, moved into
    /// place without a second copy, so finishing needs no room; with other bytes it is
    /// deleted. Answers whether it matched. When reading or moving it fails, it stays, and
    /// finishing can be tried again.
    pub fn part_finish(&self, owner: &str, hash: &Hash) -> Result<bool, StoreError> {
        let path = self.part_dir(owner)?.join(hash.to_string());
        let _one = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        // Also for writing: Windows flushes only a file that is open for it.
        let mut file = File::options().read(true).write(true).open(&path)?;
        if hash_of(&mut file)? != *hash {
            drop(file);
            fs::remove_file(&path)?;
            return Ok(false);
        }
        file.sync_all()?;
        drop(file);
        self.place(&path, hash)?;
        Ok(true)
    }

    /// Moves a file whose bytes hash to `hash` into its place. The caller holds `parts`.
    fn place(&self, from: &Path, hash: &Hash) -> Result<(), StoreError> {
        let dest = self.path(hash);
        if dest.exists() && !self.is_spoiled(hash) {
            // Same hash, same bytes: keep the existing file.
            fs::remove_file(from)?;
            return Ok(());
        }
        let dir = dest.parent().unwrap_or(&self.root);
        create_private_dir(dir)?;
        fs::rename(from, &dest)?;
        self.spoiled().remove(hash);
        sync_dir(dir)?;
        Ok(())
    }

    fn spoiled(&self) -> MutexGuard<'_, BTreeSet<Hash>> {
        self.spoiled.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_spoiled(&self, hash: &Hash) -> bool {
        self.spoiled().contains(hash)
    }

    /// Reads a stored blob again. When its bytes do not hash to its name any more, or cannot be
    /// read (a failing disk, a hand in the folder), the blob counts as missing from now on, so
    /// a good copy can take its place. The file itself stays where it is until then: it may be
    /// the only copy, and a backup goes on naming the damage. Answers whether the blob is
    /// stored and good.
    pub fn check(&self, hash: &Hash) -> Result<bool, StoreError> {
        if self.is_spoiled(hash) {
            return Ok(false);
        }
        let good = || match File::open(self.path(hash)) {
            // A file that opens and does not read is as spoiled as one with other bytes.
            Ok(mut file) => Ok(hash_of(&mut file).is_ok_and(|read| read == *hash)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(StoreError::from(e)),
        };
        if good()? {
            return Ok(true);
        }
        // Once more where no good copy can take the place meanwhile; not the first time, so
        // that a look at a good file, however large, keeps nobody from bringing another.
        let _one = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        if good()? {
            return Ok(true);
        }
        if self.path(hash).exists() {
            self.spoiled().insert(*hash);
        }
        Ok(false)
    }

    /// Drops what the owner brought of `hash`.
    pub fn part_drop(&self, owner: &str, hash: &Hash) -> Result<(), StoreError> {
        match fs::remove_file(self.part_dir(owner)?.join(hash.to_string())) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// The owner's partial files: how many, and their bytes together.
    pub fn part_usage(&self, owner: &str) -> Result<(usize, u64), StoreError> {
        let entries = match fs::read_dir(self.part_dir(owner)?) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((0, 0)),
            Err(e) => return Err(e.into()),
        };
        let mut usage = (0, 0);
        for entry in entries {
            let meta = entry?.metadata()?;
            if meta.is_file() {
                usage.0 += 1;
                usage.1 += meta.len();
            }
        }
        Ok(usage)
    }

    /// Deletes every partial file that nobody wrote to for `older_than`; answers how many.
    pub fn part_sweep(&self, older_than: std::time::Duration) -> Result<usize, StoreError> {
        let owners = match fs::read_dir(self.root.join(".part")) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e.into()),
        };
        let mut gone = 0;
        for owner in owners {
            let owner = owner?.path();
            let Ok(files) = fs::read_dir(&owner) else {
                continue;
            };
            for file in files {
                let file = file?;
                let old = file
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age >= older_than);
                if old && fs::remove_file(file.path()).is_ok() {
                    gone += 1;
                }
            }
        }
        Ok(gone)
    }

    /// The size of a stored blob.
    pub fn len(&self, hash: &Hash) -> Result<Option<u64>, StoreError> {
        if self.is_spoiled(hash) {
            return Ok(None);
        }
        match fs::metadata(self.path(hash)) {
            Ok(m) if m.is_file() => Ok(Some(m.len())),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

impl BlobStore for FsBlobStore {
    fn put(&self, expect: Option<Hash>, src: &mut dyn Read) -> Result<BlobMeta, StoreError> {
        let tmp = self.tmp_path();
        let result = write_hashed(&tmp, src);
        let (hash, size) = match result {
            Ok(v) => v,
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(e.into());
            }
        };
        if let Some(expected) = expect
            && expected != hash
        {
            let _ = fs::remove_file(&tmp);
            return Err(StoreError::HashMismatch {
                expected,
                actual: hash,
            });
        }
        let _one = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        self.place(&tmp, &hash)?;
        Ok(BlobMeta { hash, size })
    }

    fn open(&self, hash: &Hash) -> Result<Option<Box<dyn ReadSeek>>, StoreError> {
        if self.is_spoiled(hash) {
            return Ok(None);
        }
        match File::open(self.path(hash)) {
            Ok(f) => Ok(Some(Box::new(f))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn state(&self, hash: &Hash) -> BlobState {
        if self.path(hash).is_file() && !self.is_spoiled(hash) {
            BlobState::Present
        } else {
            BlobState::Missing
        }
    }
}

/// Creates `dir` and its missing parents, owner-only on Unix.
pub fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

/// The hash of what is left to read of `file`.
fn hash_of(file: &mut File) -> io::Result<Hash> {
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => return Ok(hasher.finalize().into()),
            Ok(n) => {
                hasher.update(&buf[..n]);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

fn write_hashed(path: &Path, src: &mut dyn Read) -> io::Result<(Hash, u64)> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut size = 0u64;
    loop {
        let n = match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        size += n as u64;
    }
    file.sync_all()?;
    Ok((hasher.finalize().into(), size))
}

/// Makes a rename durable on Unix by syncing the directory.
fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_open_and_state() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let bytes = b"%PDF-1.7 slides".to_vec();
        let meta = store.put(None, &mut bytes.as_slice()).unwrap();
        assert_eq!(meta.hash, Hash::of(&bytes));
        assert_eq!(meta.size, bytes.len() as u64);
        assert_eq!(store.state(&meta.hash), BlobState::Present);

        let mut back = Vec::new();
        store
            .open(&meta.hash)
            .unwrap()
            .unwrap()
            .read_to_end(&mut back)
            .unwrap();
        assert_eq!(back, bytes);

        // Storing the same bytes again is a no-op.
        assert_eq!(
            store.put(Some(meta.hash), &mut bytes.as_slice()).unwrap(),
            meta
        );
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);
    }

    #[test]
    fn a_wrong_hash_stores_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let wrong = Hash::of(b"something else");
        let err = store.put(Some(wrong), &mut &b"photo"[..]).unwrap_err();
        assert!(matches!(err, StoreError::HashMismatch { expected, .. } if expected == wrong));
        assert_eq!(store.state(&Hash::of(b"photo")), BlobState::Missing);
        assert!(store.open(&Hash::of(b"photo")).unwrap().is_none());
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);
    }

    /// Appends for the owner `dev` without caps; the length afterwards.
    fn app(store: &FsBlobStore, hash: &Hash, offset: u64, bytes: &[u8]) -> u64 {
        match store.part_append("dev", hash, offset, bytes, None).unwrap() {
            Appended::Len(len) => len,
            Appended::OverCaps => panic!("no caps were given"),
        }
    }

    /// Review of PR 151, finding 3: two requests with the same piece both found the file
    /// short and both appended, so the file held the piece twice and never matched its name.
    #[test]
    fn the_same_piece_twice_at_once_is_appended_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let piece = vec![7u8; 256 * 1024];
        for round in 0..40u32 {
            let hash = Hash::of(&round.to_le_bytes());
            std::thread::scope(|s| {
                for _ in 0..4 {
                    s.spawn(|| store.part_append("dev", &hash, 0, &piece, None).unwrap());
                }
            });
            assert_eq!(store.part_len("dev", &hash).unwrap(), piece.len() as u64);
            store.part_drop("dev", &hash).unwrap();
        }
    }

    /// Review of PR 151, finding 2: a transfer leaves room for the ink that is written next,
    /// and finishing a file needs no room of its own.
    #[test]
    fn a_piece_that_would_fill_the_disk_is_not_written_and_finishing_needs_no_room() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let bytes = vec![3u8; 100_000];
        let hash = Hash::of(&bytes);
        crate::pretend_free_space(dir.path(), Some(crate::DISK_RESERVE + 60_000));
        assert_eq!(app(&store, &hash, 0, &bytes[..50_000]), 50_000);
        // The first piece took its room: what is left is less than the next one needs.
        crate::pretend_free_space(dir.path(), Some(crate::DISK_RESERVE + 10_000));
        let refused = store.part_append("dev", &hash, 50_000, &bytes[50_000..], None);
        assert!(
            matches!(refused, Err(StoreError::NoRoom { .. })),
            "{refused:?}"
        );
        assert_eq!(
            store.part_len("dev", &hash).unwrap(),
            50_000,
            "nothing written"
        );
        crate::pretend_free_space(dir.path(), Some(crate::DISK_RESERVE + 50_000));
        assert_eq!(app(&store, &hash, 50_000, &bytes[50_000..]), 100_000);
        // The disk is full to the reserve now. The part becomes the blob where it lies.
        crate::pretend_free_space(dir.path(), Some(0));
        #[cfg(unix)]
        let part = {
            use std::os::unix::fs::MetadataExt;
            let path = dir.path().join(".part").join("dev").join(hash.to_string());
            fs::metadata(path).unwrap().ino()
        };
        assert!(store.part_finish("dev", &hash).unwrap());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(
                fs::metadata(store.path(&hash)).unwrap().ino(),
                part,
                "moved, not copied"
            );
        }
        crate::pretend_free_space(dir.path(), None);
    }

    #[test]
    fn caps_bound_what_one_owner_leaves_unfinished() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let caps = Some(PartCaps {
            files: 2,
            bytes: 25,
        });
        let h = |n: u8| Hash::of(&[n]);
        let put = |hash: &Hash, at: u64, bytes: &[u8]| {
            store.part_append("dev", hash, at, bytes, caps).unwrap()
        };
        assert_eq!(put(&h(1), 0, &[0; 10]), Appended::Len(10));
        assert_eq!(put(&h(2), 0, &[0; 10]), Appended::Len(10));
        assert_eq!(put(&h(3), 0, &[0; 1]), Appended::OverCaps, "a third file");
        assert_eq!(
            put(&h(1), 10, &[0; 6]),
            Appended::OverCaps,
            "over the bytes"
        );
        assert_eq!(put(&h(1), 10, &[0; 5]), Appended::Len(15));
        assert_eq!(store.part_usage("other").unwrap(), (0, 0));
    }

    /// What a copy that was killed left in `.tmp/` goes at the next start; a file that is
    /// being written stays.
    #[test]
    fn old_temporary_files_are_swept_at_the_start() {
        let dir = tempfile::tempdir().unwrap();
        drop(FsBlobStore::open(dir.path()).unwrap());
        let (old, fresh) = (dir.path().join(".tmp/1-0"), dir.path().join(".tmp/2-0"));
        fs::write(&old, b"left behind").unwrap();
        fs::write(&fresh, b"being written").unwrap();
        let long_ago = std::time::SystemTime::now() - 2 * TMP_AGE_MAX;
        File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        drop(FsBlobStore::open(dir.path()).unwrap());
        assert!(!old.exists());
        assert!(fresh.exists());
    }

    #[test]
    fn a_partial_file_grows_in_order_and_becomes_a_blob_only_with_its_hash() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let bytes: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        let hash = Hash::of(&bytes);
        assert_eq!(store.part_len("dev", &hash).unwrap(), 0);
        assert_eq!(app(&store, &hash, 0, &bytes[..4000]), 4000);
        // A piece at the wrong place writes nothing and says where to go on.
        assert_eq!(app(&store, &hash, 0, &bytes[..4000]), 4000);
        assert_eq!(app(&store, &hash, 9000, &bytes[9000..]), 4000);
        assert_eq!(store.part_usage("dev").unwrap(), (1, 4000));
        assert_eq!(store.part_usage("other").unwrap(), (0, 0));
        assert_eq!(store.state(&hash), BlobState::Missing, "not a blob yet");
        assert_eq!(app(&store, &hash, 4000, &bytes[4000..]), 10_000);
        assert!(store.part_finish("dev", &hash).unwrap());
        assert_eq!(store.len(&hash).unwrap(), Some(10_000));
        assert_eq!(store.part_usage("dev").unwrap(), (0, 0));

        // Other bytes under that name never become the blob.
        let wrong = Hash::of(b"another file");
        app(&store, &wrong, 0, &bytes);
        assert!(!store.part_finish("dev", &wrong).unwrap());
        assert_eq!(store.state(&wrong), BlobState::Missing);
        assert_eq!(store.part_usage("dev").unwrap(), (0, 0));
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);

        assert!(store.part_append("../up", &hash, 0, b"x", None).is_err());
        app(&store, &wrong, 0, b"left behind");
        assert_eq!(
            store
                .part_sweep(std::time::Duration::from_secs(3600))
                .unwrap(),
            0
        );
        assert_eq!(store.part_sweep(std::time::Duration::ZERO).unwrap(), 1);
        assert_eq!(store.part_usage("dev").unwrap(), (0, 0));
    }

    /// Issue 153: a file that was spoiled on the disk stayed under its name for good.
    #[test]
    fn a_spoiled_blob_counts_as_missing_until_a_good_copy_replaces_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let hash = store.put(None, &mut &bytes[..]).unwrap().hash;
        assert!(store.check(&hash).unwrap(), "a good one stays");
        assert_eq!(store.len(&hash).unwrap(), Some(200_000));

        let mut bad = bytes.clone();
        bad[70_000] ^= 1;
        let spoil = || fs::write(store.path(&hash), &bad).unwrap();
        spoil();
        assert!(!store.check(&hash).unwrap());
        assert!(!store.check(&hash).unwrap());
        assert_eq!(store.state(&hash), BlobState::Missing);
        assert_eq!(store.len(&hash).unwrap(), None);
        assert!(store.open(&hash).unwrap().is_none());
        // The file stays: it may be the only copy, and a backup names the damage.
        assert_eq!(fs::read(store.path(&hash)).unwrap(), bad);
        assert_eq!(crate::backup::blob_files(dir.path()).unwrap().len(), 1);

        app(&store, &hash, 0, &bytes);
        assert!(store.part_finish("dev", &hash).unwrap());
        assert_eq!(fs::read(store.path(&hash)).unwrap(), bytes, "replaced");
        assert_eq!(store.len(&hash).unwrap(), Some(200_000));
        assert!(store.check(&hash).unwrap());

        // The same for a file that is stored in one go.
        spoil();
        assert!(!store.check(&hash).unwrap());
        store.put(None, &mut &bytes[..]).unwrap();
        assert!(store.check(&hash).unwrap());

        let missing = Hash::of(b"never stored");
        assert!(!store.check(&missing).unwrap());
        store.put(None, &mut &b"never stored"[..]).unwrap();
        assert_eq!(store.state(&missing), BlobState::Present);
    }

    /// A file on a bad sector opens and does not read. `/proc/self/mem` answers the same way at
    /// its start.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_blob_that_cannot_be_read_is_spoiled_too() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let hash = store.put(None, &mut &b"%PDF-1.7"[..]).unwrap().hash;
        fs::remove_file(store.path(&hash)).unwrap();
        std::os::unix::fs::symlink("/proc/self/mem", store.path(&hash)).unwrap();
        assert!(File::open(store.path(&hash)).is_ok_and(|mut f| hash_of(&mut f).is_err()));
        assert!(!store.check(&hash).unwrap());
        store.put(None, &mut &b"%PDF-1.7"[..]).unwrap();
        assert!(store.check(&hash).unwrap());
    }

    /// Blobs are the owner's alone, like the rest of the data folder.
    #[cfg(unix)]
    #[test]
    fn blobs_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("blobs");
        let store = FsBlobStore::open(&root).unwrap();
        let meta = store.put(None, &mut &b"%PDF-1.7"[..]).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let file = store.path(&meta.hash);
        assert_eq!(mode(&root), 0o700);
        assert_eq!(mode(&root.join(".tmp")), 0o700);
        assert_eq!(mode(file.parent().unwrap()), 0o700);
        assert_eq!(mode(&file), 0o600);
    }
}
