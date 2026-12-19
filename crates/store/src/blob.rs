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
