//! The instance id: who this server installation is.
//!
//! Created on the first start as a UUIDv7 and kept in `<data_dir>/instance-id` (26 characters of
//! Crockford base32 and a newline). It never changes while the data lives, so an app can tell
//! that a name now points at another server. Once the store opens the server's database (M2), the
//! id moves into its `meta` table (architecture §5.1) and this file stays as the source to read
//! it from once.

use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use paigares_model::Id;

/// The file name inside the data directory.
pub const FILE: &str = "instance-id";

/// Reads the instance id of the data in `data_dir`, or creates it on the first start.
///
/// The directory is created if it is missing. A file that exists but holds no valid id is an
/// error and stays untouched: replacing it would give the same data a new identity.
pub fn load_or_create(data_dir: &Path) -> io::Result<Id> {
    let path = data_dir.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&path, &text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => create(data_dir, &path),
        Err(e) => Err(io::Error::new(
            e.kind(),
            format!("cannot read {}: {e}", path.display()),
        )),
    }
}

fn parse(path: &Path, text: &str) -> io::Result<Id> {
    Id::parse(text.trim_end_matches('\n')).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} does not hold an instance id ({e})", path.display()),
        )
    })
}

fn create(data_dir: &Path, path: &Path) -> io::Result<Id> {
    std::fs::create_dir_all(data_dir)?;
    let mut random = [0u8; 10];
    getrandom::fill(&mut random).map_err(|e| io::Error::other(format!("no randomness: {e}")))?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let id = Id::v7(now_ms, random);

    // Write a temporary file, sync it, then link it into place: a crash leaves either no id or a
    // whole one, and two servers starting on the same data agree on the first one written.
    let tmp = data_dir.join(format!(".{FILE}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        writeln!(file, "{id}")?;
        file.sync_all()?;
        match std::fs::hard_link(&tmp, path) {
            Ok(()) => Ok(id),
            // Someone else was first: their id wins.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                parse(path, &std::fs::read_to_string(path)?)
            }
            Err(e) => Err(e),
        }
    })();
    let _ = std::fs::remove_file(&tmp);
    let id = result?;
    if let Ok(dir) = std::fs::File::open(data_dir) {
        // Persist the directory entry too; not every platform can open a directory for this.
        let _ = dir.sync_all();
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn created_once_then_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let first = load_or_create(&data).unwrap();
        assert_eq!(first.version(), 7);
        assert_eq!(load_or_create(&data).unwrap(), first);
        let text = std::fs::read_to_string(data.join(FILE)).unwrap();
        assert_eq!(text, format!("{first}\n"));
        // No temporary file is left behind.
        assert_eq!(std::fs::read_dir(&data).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_file_is_an_error_and_stays() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE), "not an id\n").unwrap();
        let error = load_or_create(dir.path()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(
            std::fs::read_to_string(dir.path().join(FILE)).unwrap(),
            "not an id\n"
        );
    }
}
