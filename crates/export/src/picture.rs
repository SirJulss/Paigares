//! Slide pictures as the window rendered them (PNG or JPEG, `export.slide`): their size from the
//! header, and their pixels, decoded once to check them and again by the writer that draws
//! pixels. The bytes come over IPC, so a decoder starts only when what it will hold fits a
//! limit, and any failure only costs the slide its picture.

#[cfg(feature = "pdf")]
mod pixels;

#[cfg(feature = "pdf")]
pub use pixels::{DECODE_BYTES_MAX, Picture, decode};

/// Whether a picture is a JPEG, by its first bytes; every other one is read as a PNG.
pub fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// The extension of a picture's file, by its first bytes.
pub fn extension(bytes: &[u8]) -> &'static str {
    if is_jpeg(bytes) { "jpg" } else { "png" }
}

/// Width and height of a slide picture from its header, without decoding it, or `None` for
/// anything but a PNG or a JPEG that an export takes.
pub fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    if is_jpeg(bytes) {
        return jpeg_header(bytes).map(|h| (h.width, h.height));
    }
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let word = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    Some((word(16)?, word(20)?))
}

/// What the header of a JPEG says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct JpegHeader {
    width: u32,
    height: u32,
    /// Bytes its decoder holds beside the picture: a progressive JPEG comes in several passes
    /// over the coefficients of the whole picture.
    #[cfg_attr(not(feature = "pdf"), allow(dead_code))]
    held: u64,
}

/// Reads a JPEG's segments up to its picture data. The PDF and the LaTeX project get its bytes as
/// they are, so only what every reader of those files shows alike is taken: 8 bits, grey or YCbCr
/// (no CMYK), baseline in one scan or progressive, with its end marker, which a picture cut off on
/// the way has lost, and upright: an Exif orientation turns the picture in some readers and not in
/// others. A canvas writes nothing else.
fn jpeg_header(bytes: &[u8]) -> Option<JpegHeader> {
    if !is_jpeg(bytes) || !bytes.ends_with(&[0xFF, 0xD9]) {
        return None;
    }
    let mut at = 2;
    // The frame header with whether it is progressive, and Adobe's note on the colours.
    let mut frame: Option<(bool, &[u8])> = None;
    let mut adobe = None;
    let scan = loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        // Fill bytes may stand before a marker.
        while *bytes.get(at)? == 0xFF {
            at += 1;
        }
        let marker = bytes[at];
        let len = u16::from_be_bytes(bytes.get(at + 1..at + 3)?.try_into().ok()?);
        let end = at + 1 + usize::from(len);
        let body = bytes.get(at + 3..end)?;
        at = end;
        match marker {
            0xC0 | 0xC2 if frame.is_none() => frame = Some((marker == 0xC2, body)),
            0xE1 if body.starts_with(b"Exif\0") && !upright(body.get(6..)?) => return None,
            0xEE if body.starts_with(b"Adobe") => adobe = Some(*body.get(11)?),
            // Huffman and quantisation tables, the restart interval, a comment, other data.
            0xC4 | 0xDB | 0xDD | 0xFE | 0xE0..=0xEF => {}
            0xDA => break body,
            _ => return None,
        }
    };
    let (progressive, frame) = frame?;
    let &[8, h0, h1, w0, w1, count, ref parts @ ..] = frame else {
        return None;
    };
    // Three colours are YCbCr unless Adobe's note says otherwise.
    let colours = count == 1 || (count == 3 && adobe.is_none_or(|a| a == 1));
    if !colours || parts.len() != usize::from(count) * 3 {
        return None;
    }
    // A baseline picture is decoded row by row only when one scan holds all its colours.
    if !progressive && scan.first() != Some(&count) {
        return None;
    }
    let (mut across, mut down, mut blocks) = (1, 1, 0);
    for part in parts.chunks_exact(3) {
        let (h, v) = (u64::from(part[1] >> 4), u64::from(part[1] & 15));
        if !(1..=4).contains(&h) || !(1..=4).contains(&v) {
            return None;
        }
        (across, down) = (across.max(h), down.max(v));
        blocks += h * v;
    }
    let width = u32::from(u16::from_be_bytes([w0, w1]));
    let height = u32::from(u16::from_be_bytes([h0, h1]));
    // Two bytes for each of the 64 coefficients of a block.
    let units = u64::from(width).div_ceil(8 * across) * u64::from(height).div_ceil(8 * down);
    Some(JpegHeader {
        width,
        height,
        held: if progressive { units * blocks * 128 } else { 0 },
    })
}

/// Whether the Exif data of a JPEG leaves the picture as it is: no orientation, or 1. WebKit on
/// Apple's systems writes that 1 into every picture of a canvas.
fn upright(exif: &[u8]) -> bool {
    let big = exif.starts_with(b"MM");
    let bytes = |at: usize, n: usize| exif.get(at..at.checked_add(n)?);
    let number = |at: usize, n: usize| {
        let add = |sum: usize, b: &u8| sum << 8 | usize::from(*b);
        let b = bytes(at, n)?;
        Some(if big {
            b.iter().fold(0, add)
        } else {
            b.iter().rev().fold(0, add)
        })
    };
    // The byte order, 42, and where the first directory begins: its length, then entries of 12
    // bytes with a tag, a type, a count and the value.
    let Some((at, count)) = number(4, 4).and_then(|at| Some((at, number(at, 2)?))) else {
        return false;
    };
    (0..count).all(|i| {
        let entry = at + 2 + i * 12;
        match number(entry, 2) {
            Some(0x0112) => number(entry + 8, 2) == Some(1),
            other => other.is_some(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: &[u8] = include_bytes!("../tests/fixtures/slides/canvas.jpg");
    const PROGRESSIVE: &[u8] = include_bytes!("../tests/fixtures/slides/progressive.jpg");
    const GREY: &[u8] = include_bytes!("../tests/fixtures/slides/grey.jpg");
    const CMYK: &[u8] = include_bytes!("../tests/fixtures/slides/cmyk.jpg");

    /// `jpeg` with one more segment right after its first marker.
    fn with_segment(jpeg: &[u8], marker: u8, body: &[u8]) -> Vec<u8> {
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&[0xFF, marker]);
        out.extend_from_slice(&(body.len() as u16 + 2).to_be_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    #[test]
    fn a_png_and_a_jpeg_are_told_apart_by_their_first_bytes() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&1654u32.to_be_bytes());
        png.extend_from_slice(&930u32.to_be_bytes());
        assert_eq!((size(&png), extension(&png)), (Some((1654, 930)), "png"));
        for jpeg in [CANVAS, PROGRESSIVE, GREY] {
            assert_eq!((size(jpeg), extension(jpeg)), (Some((96, 54)), "jpg"));
        }
        for other in [
            &b""[..],
            b"GIF89a",
            b"\xff\xd8\xff",
            b"\xff\xd8\xff\xd9",
            &png[..20],
        ] {
            assert_eq!(size(other), None, "{other:?}");
        }
    }

    #[test]
    fn a_jpeg_some_readers_would_show_differently_is_refused() {
        assert_eq!(size(CMYK), None, "CMYK");
        // The Exif data of a canvas in WebKit on Apple's systems: the orientation, and a second
        // directory with the colour space.
        let apple = *b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x02\x01\x12\0\x03\0\0\0\x01\0\x01\0\0\
            \x87\x69\0\x04\0\0\0\x01\0\0\0\x26\0\0\0\0\
            \0\x01\xa0\x01\0\x03\0\0\0\x01\0\x01\0\0\0\0\0\0";
        let intel = *b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x01\0\0\0\0\0\0\0";
        assert_eq!(size(&with_segment(CANVAS, 0xE1, &apple)), Some((96, 54)));
        assert_eq!(size(&with_segment(CANVAS, 0xE1, &intel)), Some((96, 54)));
        // An orientation of 6: the picture lies on its side for the readers that look.
        for (mut turned, at) in [(apple.to_vec(), 25), (intel.to_vec(), 24)] {
            assert_eq!(turned[at], 1);
            turned[at] = 6;
            assert_eq!(size(&with_segment(CANVAS, 0xE1, &turned)), None, "turned");
        }
        let cut = with_segment(CANVAS, 0xE1, &apple[..20]);
        assert_eq!(size(&cut), None, "Exif that cannot be read");
        let adobe = |transform| [&b"Adobe\0\x64\0\0\0\0"[..], &[transform]].concat();
        let rgb = with_segment(CANVAS, 0xEE, &adobe(0));
        assert_eq!(size(&rgb), None, "RGB");
        let ycbcr = with_segment(CANVAS, 0xEE, &adobe(1));
        assert_eq!(size(&ycbcr), Some((96, 54)), "YCbCr said once more");
        let grey = with_segment(GREY, 0xEE, &adobe(0));
        assert_eq!(size(&grey), Some((96, 54)), "grey is grey");
        assert_eq!(size(&CANVAS[..CANVAS.len() - 1]), None, "no end");
        // Arithmetic coding, a lossless frame, 12 bits.
        let frame = CANVAS.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        for (at, value) in [(1, 0xC9), (1, 0xC3), (4, 12)] {
            let mut other = CANVAS.to_vec();
            other[frame + at] = value;
            assert_eq!(size(&other), None, "{value:#x}");
        }
    }
}
