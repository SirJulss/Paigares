//! Slide pictures as the window rendered them (PNG, `export.slide`): decoded once to check them,
//! and again by the writers that draw pixels. The bytes come over IPC, so the decoder has a
//! memory limit and any failure only costs the slide its picture.

use std::io::Cursor;

use png::{ColorType, Decoder, Limits, Transformations};

/// A decoded picture: straight (not premultiplied) RGBA, 8 bits per channel, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// The most memory one decode may take: a slide of 1654 × 13,248 pixels (the tallest shape the
/// PDF import allows, 8 widths) in RGBA, with room for the decoder's own buffers.
pub const DECODE_BYTES_MAX: usize = 96 << 20;

/// Decodes a PNG into RGBA, or `None` if it is not a whole, readable PNG whose picture and the
/// decoder's buffers each fit [`DECODE_BYTES_MAX`].
pub fn decode_png(bytes: &[u8]) -> Option<Picture> {
    let mut decoder = Decoder::new_with_limits(
        Cursor::new(bytes),
        Limits {
            bytes: DECODE_BYTES_MAX,
        },
    );
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    // The decoder's limit does not count the buffer the picture goes into.
    let size = reader.output_buffer_size()?;
    if size > DECODE_BYTES_MAX {
        return None;
    }
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).ok()?;
    let (width, height) = (info.width, info.height);
    let pixels = (width as usize).checked_mul(height as usize)?;
    let rgba = match info.color_type {
        ColorType::Rgba => {
            buf.truncate(pixels * 4);
            buf
        }
        ColorType::Rgb => buf[..pixels * 3]
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        ColorType::Grayscale => buf[..pixels].iter().flat_map(|&v| [v, v, v, 255]).collect(),
        ColorType::GrayscaleAlpha => buf[..pixels * 2]
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        // Expanded by `normalize_to_color8`.
        ColorType::Indexed => return None,
    };
    (rgba.len() == pixels * 4).then_some(Picture {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(w: u32, h: u32, colour: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(colour);
        e.set_depth(png::BitDepth::Eight);
        let mut writer = e.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn every_colour_type_becomes_rgba() {
        let rgb = encode(2, 1, ColorType::Rgb, &[255, 0, 0, 0, 0, 255]);
        assert_eq!(
            decode_png(&rgb).unwrap().rgba,
            vec![255, 0, 0, 255, 0, 0, 255, 255]
        );
        let grey = encode(1, 1, ColorType::Grayscale, &[100]);
        assert_eq!(decode_png(&grey).unwrap().rgba, vec![100, 100, 100, 255]);
        let rgba = encode(1, 1, ColorType::Rgba, &[1, 2, 3, 4]);
        assert_eq!(decode_png(&rgba).unwrap().rgba, vec![1, 2, 3, 4]);
    }

    #[test]
    fn broken_or_huge_pictures_are_refused() {
        assert!(decode_png(b"\x89PNG\r\n\x1a\nnot really").is_none());
        let good = encode(4, 4, ColorType::Rgb, &[7; 48]);
        // Cut off in the middle of its data.
        assert!(decode_png(&good[..good.len() - 20]).is_none());
        // A valid header that claims 60,000 × 60,000 pixels: above the memory limit.
        let mut huge = good.clone();
        huge[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        huge[20..24].copy_from_slice(&60_000u32.to_be_bytes());
        let crc = crate::zip::crc32(&huge[12..29]);
        huge[29..33].copy_from_slice(&crc.to_be_bytes());
        assert!(decode_png(&huge).is_none());
    }
}
