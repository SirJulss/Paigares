//! Blobs on disk under their BLAKE3 hash: `blobs/<first two hex digits>/<64 hex digits>`.
//! A write goes to `.tmp/`, is hashed while streaming, synced, then renamed into place, so a blob
//! file is always complete and matches its name.
//!
//! Like the rest of the data folder, blobs are the owner's alone: on Unix every directory is
//! created with mode 0700 and every file with 0600.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use paigares_model::Hash;

use crate::{BlobMeta, BlobState, BlobStore, ReadSeek, StoreError};

/// Blobs in a directory.
#[derive(Debug)]
pub struct FsBlobStore {
    root: PathBuf,
    tmp_counter: AtomicU64,
}

impl FsBlobStore {
    /// Uses (and creates) `root` for blobs.
    pub fn open(root: impl Into<PathBuf>) -> io::Result<FsBlobStore> {
        let root = root.into();
        create_private_dir(&root.join(".tmp"))?;
        Ok(FsBlobStore {
            root,
            tmp_counter: AtomicU64::new(0),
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

    /// Appends `bytes` at `offset`, which must be where the partial file ends; answers its
    /// length afterwards. With another offset nothing is written and the length says where to
    /// go on.
    pub fn part_append(
        &self,
        owner: &str,
        hash: &Hash,
        offset: u64,
        bytes: &[u8],
    ) -> Result<u64, StoreError> {
        let dir = self.part_dir(owner)?;
        let have = self.part_len(owner, hash)?;
        if have != offset {
            return Ok(have);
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
        Ok(have + bytes.len() as u64)
    }

    /// Ends a partial file: it becomes the blob `hash` when its bytes hash to that, and is
    /// deleted either way. Answers whether it matched.
    pub fn part_finish(&self, owner: &str, hash: &Hash) -> Result<bool, StoreError> {
        let path = self.part_dir(owner)?.join(hash.to_string());
        let stored = match File::open(&path) {
            Ok(mut file) => self.put(Some(*hash), &mut file),
            Err(e) => Err(e.into()),
        };
        let _ = fs::remove_file(&path);
        match stored {
            Ok(_) => Ok(true),
            Err(StoreError::HashMismatch { .. }) => Ok(false),
            Err(e) => Err(e),
        }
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
        let dest = self.path(&hash);
        if dest.exists() {
            // Same hash, same bytes: keep the existing file.
            fs::remove_file(&tmp)?;
        } else {
            let dir = dest.parent().unwrap_or(&self.root);
            create_private_dir(dir)?;
            fs::rename(&tmp, &dest)?;
            sync_dir(dir)?;
        }
        Ok(BlobMeta { hash, size })
    }

    fn open(&self, hash: &Hash) -> Result<Option<Box<dyn ReadSeek>>, StoreError> {
        match File::open(self.path(hash)) {
            Ok(f) => Ok(Some(Box::new(f))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn state(&self, hash: &Hash) -> BlobState {
        if self.path(hash).is_file() {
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

    #[test]
    fn a_partial_file_grows_in_order_and_becomes_a_blob_only_with_its_hash() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsBlobStore::open(dir.path()).unwrap();
        let bytes: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        let hash = Hash::of(&bytes);
        assert_eq!(store.part_len("dev", &hash).unwrap(), 0);
        assert_eq!(
            store.part_append("dev", &hash, 0, &bytes[..4000]).unwrap(),
            4000
        );
        // A piece at the wrong place writes nothing and says where to go on.
        assert_eq!(
            store.part_append("dev", &hash, 0, &bytes[..4000]).unwrap(),
            4000
        );
        assert_eq!(
            store
                .part_append("dev", &hash, 9000, &bytes[9000..])
                .unwrap(),
            4000
        );
        assert_eq!(store.part_usage("dev").unwrap(), (1, 4000));
        assert_eq!(store.part_usage("other").unwrap(), (0, 0));
        assert_eq!(store.state(&hash), BlobState::Missing, "not a blob yet");
        assert_eq!(
            store
                .part_append("dev", &hash, 4000, &bytes[4000..])
                .unwrap(),
            10_000
        );
        assert!(store.part_finish("dev", &hash).unwrap());
        assert_eq!(store.len(&hash).unwrap(), Some(10_000));
        assert_eq!(store.part_usage("dev").unwrap(), (0, 0));

        // Other bytes under that name never become the blob.
        let wrong = Hash::of(b"another file");
        store.part_append("dev", &wrong, 0, &bytes).unwrap();
        assert!(!store.part_finish("dev", &wrong).unwrap());
        assert_eq!(store.state(&wrong), BlobState::Missing);
        assert_eq!(store.part_usage("dev").unwrap(), (0, 0));
        assert_eq!(fs::read_dir(dir.path().join(".tmp")).unwrap().count(), 0);

        assert!(store.part_append("../up", &hash, 0, b"x").is_err());
        store.part_append("dev", &wrong, 0, b"left behind").unwrap();
        assert_eq!(
            store
                .part_sweep(std::time::Duration::from_secs(3600))
                .unwrap(),
            0
        );
        assert_eq!(store.part_sweep(std::time::Duration::ZERO).unwrap(), 1);
        assert_eq!(store.part_usage("dev").unwrap(), (0, 0));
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
