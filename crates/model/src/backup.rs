//! Backups of a data directory: `paigares backup`, `verify` and `restore` (plan "Datenmodell und
//! Speicher", Backup; architecture §5.6). The handlers are in `paigares_core::backup`.
//!
//! These are not calls of an open core: a backup is taken while the app or the server has the
//! data directory open, and a restore needs the directory closed. They act on directories, and
//! the server's command line runs them.
//!
//! A backup is a directory:
//!
//! ```text
//! <backup>/manifest.json         the manifest: format, schema, every file with size and BLAKE3
//! <backup>/library.sqlite        the database (a hub's is paigares.sqlite), one consistent copy
//! <backup>/instance-id           the server's identity, if the data directory has one
//! <backup>/blobs/<ab>/<ab…>      every blob, under its hash as in the data directory
//! ```
//!
//! Reports name defects by kind, file path inside the backup, document id and blob hash, never
//! by note content.

use serde::{Deserialize, Serialize};

use crate::{DocId, Hash};

/// The version of the backup layout this build writes and reads.
pub const FORMAT: u32 = 1;

/// The manifest's file name inside a backup.
pub const MANIFEST_FILE: &str = "manifest.json";

/// Takes a backup of the data directory `data` into the new directory `target`, while the app
/// or the server may be running. The copy appears under `target` only when it is complete.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupCreate {
    /// The data directory.
    pub data: String,
    /// Where the backup goes; must not exist yet.
    pub target: String,
}

/// Checks a backup: the manifest, every file's size and hash, the database's integrity, every
/// document, and every blob the documents refer to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupVerify {
    /// The backup directory.
    pub backup: String,
}

/// Restores a backup into the data directory `data` after checking it. The directory must not
/// be in use; one that is not empty is refused unless `replace`, which moves it aside (never
/// deletes it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRestore {
    /// The backup directory.
    pub backup: String,
    /// The data directory to restore into.
    pub data: String,
    /// Move a data directory that is not empty aside instead of refusing.
    pub replace: bool,
}

/// What a backup holds (`manifest.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The layout version ([`FORMAT`]).
    pub format: u32,
    /// The Paigares version that wrote it.
    pub version: String,
    /// When the backup was taken, in ms since the Unix epoch.
    pub created_ms: u64,
    /// The database schema (`user_version`).
    pub schema: u32,
    /// The database files among [`Manifest::files`].
    pub databases: Vec<String>,
    /// Every file, by its path inside the backup with `/` between parts.
    pub files: Vec<ManifestFile>,
}

/// A file of a backup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    /// The path inside the backup.
    pub path: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its BLAKE3 hash.
    pub blake3: Hash,
}

/// What a backup wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupReport {
    /// The database schema.
    pub schema: u32,
    /// Files written, the manifest not counted.
    pub files: u32,
    /// Of these, blobs.
    pub blobs: u32,
    /// Their bytes.
    pub bytes: u64,
    /// Damage found in the data directory while copying (a blob whose bytes do not match its
    /// name). The backup keeps such a file as it is and `verify` reports it too.
    pub defects: Vec<Defect>,
}

/// The result of checking a backup.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyReport {
    /// True when there is no defect.
    pub ok: bool,
    /// Files the manifest lists.
    pub files: u32,
    /// Of these, blobs.
    pub blobs: u32,
    /// Documents checked.
    pub docs: u32,
    /// Every defect found.
    pub defects: Vec<Defect>,
}

/// The result of a restore.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreReport {
    /// True when the backup is now the data directory; false when the check found defects and
    /// nothing was changed.
    pub restored: bool,
    /// The check of the backup before restoring.
    pub verify: VerifyReport,
    /// Where the earlier data directory went (`--replace`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_aside: Option<String>,
    /// The restored directory is in place, but the system did not confirm that the rename
    /// reached the disk.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsynced: bool,
}

/// One defect of a backup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Defect {
    /// What is wrong.
    pub kind: DefectKind,
    /// The file inside the backup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<DocId>,
    /// The blob.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<Hash>,
}

impl Defect {
    /// A defect of `kind` with nothing else named.
    pub fn new(kind: DefectKind) -> Defect {
        Defect {
            kind,
            path: None,
            doc: None,
            blob: None,
        }
    }

    /// The same defect at a file.
    pub fn at(mut self, path: impl Into<String>) -> Defect {
        self.path = Some(path.into());
        self
    }
}

/// What is wrong with a backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DefectKind {
    /// There is no `manifest.json`: the backup is incomplete (a run that was stopped leaves its
    /// files under a temporary name without one).
    ManifestMissing,
    /// The manifest is not valid JSON of the expected shape (for example cut short), or names
    /// no database.
    ManifestUnreadable,
    /// The manifest has a layout version this build does not know.
    FormatUnknown,
    /// The backup was written by a newer Paigares; this build cannot check it.
    SchemaTooNew,
    /// The manifest names a path that is not one a backup holds, or names it twice.
    PathInvalid,
    /// A file the manifest lists is missing or not a regular file.
    FileMissing,
    /// A file has another size than the manifest says.
    FileSize,
    /// A file's bytes do not match its hash (in the manifest, or a blob's name).
    FileHash,
    /// The database does not open.
    DatabaseUnreadable,
    /// SQLite's `integrity_check` found damage.
    DatabaseCorrupt,
    /// The database's tables, indexes, triggers or views differ from what this build's
    /// migrations create (an extra trigger, a view in place of a table). Nothing in the database
    /// is read after this.
    SchemaAltered,
    /// The database's schema differs from the manifest's.
    SchemaDiffers,
    /// A document's stored updates do not load.
    DocUnreadable,
    /// A document loads but fails its checks.
    DocInvalid,
    /// A document refers to a blob the backup does not hold.
    BlobMissing,
    /// The version the database notes for a document (for the sync connection) is not that of
    /// the document it stores: the device would not ask for, or send, what the note leaves out.
    VersionWrong,
}

impl DefectKind {
    /// The name in reports.
    pub fn as_str(self) -> &'static str {
        match self {
            DefectKind::ManifestMissing => "manifest_missing",
            DefectKind::ManifestUnreadable => "manifest_unreadable",
            DefectKind::FormatUnknown => "format_unknown",
            DefectKind::SchemaTooNew => "schema_too_new",
            DefectKind::PathInvalid => "path_invalid",
            DefectKind::FileMissing => "file_missing",
            DefectKind::FileSize => "file_size",
            DefectKind::FileHash => "file_hash",
            DefectKind::DatabaseUnreadable => "database_unreadable",
            DefectKind::DatabaseCorrupt => "database_corrupt",
            DefectKind::SchemaAltered => "schema_altered",
            DefectKind::SchemaDiffers => "schema_differs",
            DefectKind::DocUnreadable => "doc_unreadable",
            DefectKind::DocInvalid => "doc_invalid",
            DefectKind::BlobMissing => "blob_missing",
            DefectKind::VersionWrong => "version_wrong",
        }
    }
}

/// `text` with every control character written as `\u{…}` (and `\` as `\\`), so a file name
/// from a manifest cannot start a new report line or send terminal escapes.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

fn defect_lines(out: &mut String, defects: &[Defect]) {
    use std::fmt::Write;
    for d in defects {
        let _ = write!(out, "defect {}", d.kind.as_str());
        if let Some(path) = &d.path {
            let _ = write!(out, " file {}", escape(path));
        }
        if let Some(doc) = d.doc {
            let _ = write!(out, " document {doc}");
        }
        if let Some(blob) = d.blob {
            let _ = write!(out, " blob {blob}");
        }
        out.push('\n');
    }
}

impl BackupReport {
    /// The report as a few lines of text.
    pub fn text(&self) -> String {
        let mut out = format!(
            "Paigares backup: {}\nschema {}, files {} (blobs {}), {} bytes\n",
            if self.defects.is_empty() {
                "ok"
            } else {
                "DAMAGE IN THE DATA DIRECTORY"
            },
            self.schema,
            self.files,
            self.blobs,
            self.bytes
        );
        defect_lines(&mut out, &self.defects);
        out
    }
}

impl VerifyReport {
    /// The report as a few lines of text.
    pub fn text(&self) -> String {
        let mut out = format!(
            "Paigares backup check: {}\nfiles {} (blobs {}), documents {}\n",
            if self.ok { "ok" } else { "DEFECTS" },
            self.files,
            self.blobs,
            self.docs
        );
        defect_lines(&mut out, &self.defects);
        out
    }
}

impl RestoreReport {
    /// The report as a few lines of text.
    pub fn text(&self) -> String {
        let mut out = self.verify.text();
        out.push_str(if self.restored {
            "Restored.\n"
        } else {
            "Not restored: the backup has defects; the data directory is unchanged.\n"
        });
        if let Some(old) = &self.moved_aside {
            out.push_str(&format!(
                "The earlier data directory is now {}\n",
                escape(old)
            ));
        }
        if self.unsynced {
            out.push_str(
                "The system did not confirm that the restored directory is on disk; \
                 run sync before switching the machine off.\n",
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_keeps_text_and_writes_controls_visibly() {
        assert_eq!(escape("blobs/ab/üx"), "blobs/ab/üx");
        assert_eq!(escape("a\nb\x1b[2J\\"), "a\\u{a}b\\u{1b}[2J\\\\");
        let r = VerifyReport {
            defects: vec![Defect::new(DefectKind::FileMissing).at("x\nPaigares backup check: ok")],
            ..VerifyReport::default()
        };
        assert_eq!(r.text().lines().count(), 3);
    }
}
