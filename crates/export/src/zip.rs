//! A zip archive of stored (uncompressed) files: the LaTeX project and the images of several pages.
//!
//! Our own writer rather than a crate: an export needs only to write a handful of files, every
//! unzip tool and Overleaf read stored entries, and the format of the local header, the central
//! directory and CRC-32 is a few dozen lines. Names are UTF-8 (flag bit 11); the time is fixed at
//! 1 January 1980, so the same project gives the same bytes.

/// The CRC-32 (IEEE) of `bytes`.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Why an archive cannot be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ZipError {
    /// More than 65,535 files, or a file or the archive above 4 GiB (zip64 is not written).
    #[error("the archive is too large")]
    TooLarge,
    /// A name that is empty, absolute, longer than 65,535 bytes or with a `..` part.
    #[error("a file name is not a relative path")]
    BadName,
}

fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= usize::from(u16::MAX)
        && !name.starts_with('/')
        && !name.contains('\\')
        && name.split('/').all(|part| !part.is_empty() && part != "..")
}

/// The archive of `files` (name, bytes), in the order given.
pub fn stored(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, ZipError> {
    let mut archive = Archive::default();
    for (name, bytes) in files {
        archive.add(name, bytes)?;
    }
    archive.finish()
}

/// An archive written file by file, so a writer of many large files (the images export) never
/// holds them all beside the archive.
#[derive(Debug, Default)]
pub struct Archive {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl Archive {
    /// Appends a file. After an error the archive is not to be used any more.
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), ZipError> {
        let Archive {
            out,
            central,
            count,
        } = self;
        *count = count.checked_add(1).ok_or(ZipError::TooLarge)?;
        if !name_ok(name) {
            return Err(ZipError::BadName);
        }
        let size = u32::try_from(bytes.len()).map_err(|_| ZipError::TooLarge)?;
        let offset = u32::try_from(out.len()).map_err(|_| ZipError::TooLarge)?;
        let crc = crc32(bytes);
        let name_len = name.len() as u16;
        // Local file header.
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time 00:00
        out.extend_from_slice(&0x0021u16.to_le_bytes()); // date 1980-01-01
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // no extra field
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(bytes);
        // Its entry in the central directory.
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // made by
        central.extend_from_slice(&20u16.to_le_bytes()); // needed
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x0021u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        central.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
        Ok(())
    }

    /// The archive with its central directory.
    pub fn finish(self) -> Result<Vec<u8>, ZipError> {
        let Archive {
            mut out,
            central,
            count,
        } = self;
        let start = u32::try_from(out.len()).map_err(|_| ZipError::TooLarge)?;
        let length = u32::try_from(central.len()).map_err(|_| ZipError::TooLarge)?;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&start.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        u32::try_from(out.len()).map_err(|_| ZipError::TooLarge)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_the_check_string() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn an_archive_lists_its_files() {
        let zip = stored(&[
            ("main.tex".into(), b"\\documentclass{article}".to_vec()),
            ("figures/a.pdf".into(), vec![1, 2, 3]),
        ])
        .unwrap();
        assert_eq!(&zip[..4], b"PK\x03\x04");
        let end = zip.len() - 22;
        assert_eq!(&zip[end..end + 4], b"PK\x05\x06");
        assert_eq!(u16::from_le_bytes([zip[end + 10], zip[end + 11]]), 2);
        assert!(stored(&[("../x".into(), vec![])]).is_err());
        assert!(stored(&[("/x".into(), vec![])]).is_err());
        assert_eq!(stored(&[]).unwrap().len(), 22);
    }

    #[test]
    fn an_archive_written_file_by_file_is_the_same() {
        let files = [
            ("Seite 01.png".to_string(), vec![1u8; 300]),
            ("Seite 02.png".to_string(), vec![2u8; 70_000]),
        ];
        let mut archive = Archive::default();
        for (name, bytes) in &files {
            archive.add(name, bytes).unwrap();
        }
        let zip = archive.finish().unwrap();
        assert_eq!(zip, stored(&files).unwrap());
        // The second file's entry in the central directory points at its header.
        let start = 2 * (30 + 12) + 300 + 70_000;
        let entry = &zip[start + 46 + 12..];
        let at = u32::from_le_bytes(entry[42..46].try_into().unwrap()) as usize;
        assert_eq!(at, 30 + 12 + 300);
        assert_eq!(&zip[at..at + 4], b"PK\x03\x04");
    }
}
