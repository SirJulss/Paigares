//! Blobs (PDF files) beside the documents (plan "Sync, Server und Zusammenarbeit", "Blobs";
//! ADR-0051): what both ends of a transfer agree on. Blobs do not travel in frames. A device
//! brings and fetches them over HTTP with its device token, in pieces of at most
//! [`BLOB_PIECE_BYTES`], so neither end ever holds a whole file in memory and a transfer goes
//! on where it stopped:
//!
//! - `GET /api/v1/blobs/<hash>` with `Range: bytes=<from>-` answers `206` with at most one
//!   piece and `Content-Range: bytes <from>-<to>/<size>`; the device asks again from `<to>+1`
//!   until it has `<size>` bytes. `404` for a blob that is not there and for one that no
//!   document of the account shows, without telling them apart.
//! - `GET /api/v1/blobs/<hash>/upload` answers [`BlobUpload`]: whether the server has the
//!   blob, and how many bytes of it this device has brought so far.
//! - `PUT /api/v1/blobs/<hash>` with `Content-Range: bytes <from>-<to>/<size>` and one piece
//!   appends it and answers [`BlobUpload`]; `409` with [`BlobUpload`] when `<from>` is not
//!   where the server's copy ends. The piece that completes the file is hashed with BLAKE3:
//!   only bytes that hash to `<hash>` become a blob, others are dropped with `422`.
//! - `POST /api/v1/blobs/<hash>/check` tells the server that its copy arrived spoiled or not at
//!   all. It reads the copy again and answers [`BlobUpload`]; a spoiled copy counts as missing
//!   from then on, until a good one replaces it. `429` while it looks at another.
//!
//! A server from before these routes answers `404` to all of them, which a device takes as
//! "not here yet" and tries again later; the document sync is not involved.

use paigares_model::Hash;
use serde::{Deserialize, Serialize};

/// Most bytes of a blob in one request or answer.
pub const BLOB_PIECE_BYTES: usize = 4 * 1024 * 1024;

/// The largest blob: the largest PDF the app imports.
pub const BLOB_MAX_BYTES: u64 = paigares_model::pdf::PDF_BYTES_MAX;

/// Unfinished uploads one device may leave on the server at once.
pub const BLOB_PARTS_MAX: usize = 4;

/// Their bytes together: two of the largest blobs.
pub const BLOB_PARTS_BYTES_MAX: u64 = 2 * BLOB_MAX_BYTES;

/// An unfinished upload nobody added to for this long is dropped.
pub const BLOB_PART_AGE_MAX_S: u64 = 24 * 60 * 60;

/// Where an upload stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobUpload {
    /// The server has the blob; nothing is left to send.
    pub stored: bool,
    /// Bytes of it this device has brought so far: where the next piece starts.
    pub offset: u64,
}

/// The path of a blob's routes.
pub fn blob_path(hash: &Hash) -> String {
    format!("/api/v1/blobs/{hash}")
}

/// `bytes <from>-<to>/<size>` of a `Content-Range`: the first byte, the last byte and the size
/// of the whole. `bytes */<size>` (an empty blob) answers `None` for the bytes.
pub fn parse_content_range(value: &str) -> Option<(Option<(u64, u64)>, u64)> {
    let (range, size) = value.trim().strip_prefix("bytes ")?.split_once('/')?;
    let size: u64 = size.trim().parse().ok()?;
    if range.trim() == "*" {
        return Some((None, size));
    }
    let (from, to) = range.split_once('-')?;
    let (from, to): (u64, u64) = (from.trim().parse().ok()?, to.trim().parse().ok()?);
    (from <= to && to < size).then_some((Some((from, to)), size))
}

/// The first byte a `Range: bytes=<from>-[<to>]` asks for, and the last if it names one.
pub fn parse_range(value: &str) -> Option<(u64, Option<u64>)> {
    let (from, to) = value.trim().strip_prefix("bytes=")?.split_once('-')?;
    let from: u64 = from.trim().parse().ok()?;
    let to = match to.trim() {
        "" => None,
        to => Some(to.parse::<u64>().ok().filter(|to| *to >= from)?),
    };
    Some((from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("bytes=0-"), Some((0, None)));
        assert_eq!(parse_range("bytes=5-9"), Some((5, Some(9))));
        assert_eq!(parse_range("bytes=9-5"), None);
        assert_eq!(parse_range("bytes=-5"), None);
        assert_eq!(parse_range("lines=1-2"), None);
        assert_eq!(
            parse_content_range("bytes 0-3/10"),
            Some((Some((0, 3)), 10))
        );
        assert_eq!(parse_content_range("bytes */0"), Some((None, 0)));
        assert_eq!(parse_content_range("bytes 4-3/10"), None);
        assert_eq!(parse_content_range("bytes 0-10/10"), None);
    }
}
