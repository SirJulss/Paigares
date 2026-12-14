//! LEB128 reading and writing. The reader accepts only the shortest encoding of each value, so a
//! decoded stroke always re-encodes to the same bytes.

use alloc::vec::Vec;

use crate::error::{DecodeError, ErrorKind};

/// Appends `v` as unsigned LEB128.
pub(crate) fn put_uleb(out: &mut Vec<u8>, mut v: u64) {
    loop {
        // Truncation is the point: the low 7 bits form the next group.
        let group = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(group);
            return;
        }
        out.push(group | 0x80);
    }
}

/// The number of bytes [`put_uleb`] writes for `v`.
pub(crate) const fn uleb_len(v: u64) -> usize {
    // 7 bits per byte; 0 takes one byte like every value below 128.
    let bits = 64 - (v | 1).leading_zeros() as usize;
    bits.div_ceil(7)
}

/// Appends `v` as zigzag-mapped LEB128.
pub(crate) fn put_zigzag(out: &mut Vec<u8>, v: i64) {
    put_uleb(out, zigzag(v));
}

/// Maps signed to unsigned so that small magnitudes get small codes: 0, -1, 1, -2, 2 ...
pub(crate) const fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

/// The inverse of [`zigzag`].
pub(crate) const fn unzigzag(u: u64) -> i64 {
    ((u >> 1) as i64) ^ -((u & 1) as i64)
}

/// A cursor over the input that reports byte offsets in its errors.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) const fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader { bytes, pos: 0 }
    }

    /// Offset of the next byte.
    pub(crate) const fn pos(&self) -> usize {
        self.pos
    }

    /// Bytes not read yet.
    pub(crate) const fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    /// An error for input that ends before the stroke does.
    pub(crate) const fn end(&self) -> DecodeError {
        DecodeError::new(self.bytes.len(), ErrorKind::UnexpectedEnd)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, DecodeError> {
        let b = *self.bytes.get(self.pos).ok_or_else(|| self.end())?;
        self.pos += 1;
        Ok(b)
    }

    pub(crate) fn u16_le(&mut self) -> Result<u16, DecodeError> {
        let lo = self.u8()?;
        let hi = self.u8()?;
        Ok(u16::from_le_bytes([lo, hi]))
    }

    /// Reads unsigned LEB128 of at most 64 bits in its shortest form.
    pub(crate) fn uleb(&mut self) -> Result<u64, DecodeError> {
        let start = self.pos;
        let mut value = 0u64;
        let mut shift = 0u32;
        loop {
            let byte = self.u8()?;
            let group = u64::from(byte & 0x7f);
            // The tenth group holds bit 63 only.
            if shift == 63 && group > 1 {
                return Err(DecodeError::new(start, ErrorKind::VarintOverflow));
            }
            value |= group << shift;
            if byte & 0x80 == 0 {
                // A last group of zero means a shorter encoding existed.
                if byte == 0 && shift > 0 {
                    return Err(DecodeError::new(start, ErrorKind::OverlongVarint));
                }
                return Ok(value);
            }
            shift += 7;
            if shift > 63 {
                return Err(DecodeError::new(start, ErrorKind::VarintOverflow));
            }
        }
    }

    /// Reads a zigzag-mapped LEB128 value.
    pub(crate) fn zigzag(&mut self) -> Result<i64, DecodeError> {
        self.uleb().map(unzigzag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(v: u64) -> Vec<u8> {
        let mut out = Vec::new();
        put_uleb(&mut out, v);
        out
    }

    #[test]
    fn the_length_is_what_is_written() {
        for shift in 0..64 {
            for v in [1u64 << shift, (1u64 << shift) - 1, (1u64 << shift) + 1] {
                assert_eq!(uleb_len(v), enc(v).len(), "{v}");
            }
        }
        assert_eq!(uleb_len(u64::MAX), 10);
    }

    #[test]
    fn known_encodings() {
        assert_eq!(enc(0), [0x00]);
        assert_eq!(enc(1), [0x01]);
        assert_eq!(enc(127), [0x7f]);
        assert_eq!(enc(128), [0x80, 0x01]);
        assert_eq!(enc(300), [0xac, 0x02]);
        assert_eq!(enc(u64::MAX).len(), 10);
        assert_eq!(enc(u64::MAX)[9], 0x01);
    }

    #[test]
    fn reads_back_boundaries() {
        for v in [
            0,
            1,
            63,
            64,
            127,
            128,
            16_383,
            16_384,
            u64::from(u32::MAX),
            u64::MAX,
        ] {
            let bytes = enc(v);
            let mut r = Reader::new(&bytes);
            assert_eq!(r.uleb(), Ok(v));
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn zigzag_order() {
        let order: Vec<u64> = [0i64, -1, 1, -2, 2].iter().map(|v| zigzag(*v)).collect();
        assert_eq!(order, [0, 1, 2, 3, 4]);
        for v in [0, 1, -1, i64::MAX, i64::MIN, 1 << 24, -(1 << 24)] {
            assert_eq!(unzigzag(zigzag(v)), v);
        }
    }

    #[test]
    fn rejects_overlong() {
        for bytes in [&[0x80, 0x00][..], &[0x81, 0x00], &[0xff, 0x80, 0x00]] {
            let mut r = Reader::new(bytes);
            assert_eq!(r.uleb().map_err(|e| e.kind), Err(ErrorKind::OverlongVarint));
        }
    }

    #[test]
    fn rejects_overflow() {
        // Eleven groups.
        let eleven = [
            0x80u8, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x81, 0x01,
        ];
        let mut r = Reader::new(&eleven);
        assert_eq!(r.uleb().map_err(|e| e.kind), Err(ErrorKind::VarintOverflow));
        // Ten groups, but the last one carries more than bit 63.
        let ten = [0xffu8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x02];
        let mut r = Reader::new(&ten);
        assert_eq!(r.uleb().map_err(|e| e.kind), Err(ErrorKind::VarintOverflow));
    }

    #[test]
    fn reports_short_input() {
        let mut r = Reader::new(&[0x80]);
        assert_eq!(r.uleb(), Err(DecodeError::new(1, ErrorKind::UnexpectedEnd)));
    }
}
