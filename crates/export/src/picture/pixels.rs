//! The pixels of a slide picture.

use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};

use png::{ColorType, Decoder, Limits, Transformations};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use super::{is_jpeg, jpeg_header};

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

/// Decodes a slide picture into RGBA, or `None` if it is not a whole, readable PNG or JPEG whose
/// pixels fit [`DECODE_BYTES_MAX`]. A decoder that panics on the bytes answers `None` too.
pub fn decode(bytes: &[u8]) -> Option<Picture> {
    catch_unwind(AssertUnwindSafe(|| {
        if is_jpeg(bytes) {
            decode_jpeg(bytes)
        } else {
            decode_png(bytes)
        }
    }))
    .ok()
    .flatten()
}

/// A JPEG `jpeg_header` takes. The size of its pixels and of what the decoder holds beside them
/// is known before it starts.
fn decode_jpeg(bytes: &[u8]) -> Option<Picture> {
    let head = jpeg_header(bytes)?;
    let size = u64::from(head.width) * u64::from(head.height) * 4;
    if size + head.held > DECODE_BYTES_MAX as u64 {
        return None;
    }
    let (width, height) = (head.width as usize, head.height as usize);
    // Strict: what breaks JPEG's rules is refused, not drawn as far as it goes. Without the
    // decoder's unsafe SIMD paths, as the bytes are not ours.
    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .set_use_unsafe(false)
        .set_max_width(width)
        .set_max_height(height)
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().ok()?;
    let colours = decoder.input_colorspace()?;
    if decoder.dimensions()? != (width, height)
        || !matches!(colours, ColorSpace::Luma | ColorSpace::YCbCr)
    {
        return None;
    }
    let mut rgba = vec![0; size as usize];
    decoder.decode_into(&mut rgba).ok()?;
    Some(Picture {
        width: head.width,
        height: head.height,
        rgba,
    })
}

/// A PNG whose picture and the decoder's buffers each fit [`DECODE_BYTES_MAX`].
fn decode_png(bytes: &[u8]) -> Option<Picture> {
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
    use proptest::prelude::*;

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
            decode(&rgb).unwrap().rgba,
            vec![255, 0, 0, 255, 0, 0, 255, 255]
        );
        let grey = encode(1, 1, ColorType::Grayscale, &[100]);
        assert_eq!(decode(&grey).unwrap().rgba, vec![100, 100, 100, 255]);
        let rgba = encode(1, 1, ColorType::Rgba, &[1, 2, 3, 4]);
        assert_eq!(decode(&rgba).unwrap().rgba, vec![1, 2, 3, 4]);
    }

    #[test]
    fn a_broken_or_huge_png_is_refused() {
        assert!(decode(b"\x89PNG\r\n\x1a\nnot really").is_none());
        let good = encode(4, 4, ColorType::Rgb, &[7; 48]);
        // Cut off in the middle of its data.
        assert!(decode(&good[..good.len() - 20]).is_none());
        // A valid header that claims 60,000 × 60,000 pixels: above the memory limit.
        let mut huge = good.clone();
        huge[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        huge[20..24].copy_from_slice(&60_000u32.to_be_bytes());
        let crc = crate::zip::crc32(&huge[12..29]);
        huge[29..33].copy_from_slice(&crc.to_be_bytes());
        assert!(decode(&huge).is_none());
    }

    const CANVAS: &[u8] = include_bytes!("../../tests/fixtures/slides/canvas.jpg");
    const PROGRESSIVE: &[u8] = include_bytes!("../../tests/fixtures/slides/progressive.jpg");
    const GREY: &[u8] = include_bytes!("../../tests/fixtures/slides/grey.jpg");
    const CMYK: &[u8] = include_bytes!("../../tests/fixtures/slides/cmyk.jpg");

    /// `jpeg` with another width and height in its frame header.
    fn sized(jpeg: &[u8], w: u16, h: u16) -> Vec<u8> {
        let at = (0..jpeg.len())
            .find(|&i| jpeg[i] == 0xFF && matches!(jpeg[i + 1], 0xC0 | 0xC2))
            .unwrap();
        let mut out = jpeg.to_vec();
        out[at + 5..at + 7].copy_from_slice(&h.to_be_bytes());
        out[at + 7..at + 9].copy_from_slice(&w.to_be_bytes());
        out
    }

    /// `jpeg` without its segments of one kind up to the first scan.
    fn without(jpeg: &[u8], marker: u8) -> Vec<u8> {
        let mut out = jpeg[..2].to_vec();
        let mut at = 2;
        while jpeg[at + 1] != 0xDA {
            let end = at + 2 + usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
            if jpeg[at + 1] != marker {
                out.extend_from_slice(&jpeg[at..end]);
            }
            at = end;
        }
        out.extend_from_slice(&jpeg[at..]);
        out
    }

    #[test]
    fn baseline_progressive_and_grey_jpegs_become_rgba() {
        // A colour in each quarter: blue, white, red, black.
        let middles = [(24, 13), (72, 13), (24, 40), (72, 40)];
        let colours = [[20, 40, 200], [255; 3], [200, 20, 20], [16; 3]];
        for (jpeg, grey) in [(CANVAS, false), (PROGRESSIVE, false), (GREY, true)] {
            let p = decode(jpeg).unwrap();
            assert_eq!((p.width, p.height, p.rgba.len()), (96, 54, 96 * 54 * 4));
            for ((x, y), colour) in middles.into_iter().zip(colours) {
                let at = (y * 96 + x) * 4;
                let [r, g, b]: [i32; 3] = colour;
                let luma = (299 * r + 587 * g + 114 * b) / 1000;
                let want = if grey { [luma; 3] } else { colour };
                for (got, want) in p.rgba[at..at + 3].iter().zip(want) {
                    assert!((i32::from(*got) - want).abs() <= 4, "{x},{y}: {got} {want}");
                }
                assert_eq!(p.rgba[at + 3], 255);
            }
        }
    }

    #[test]
    fn a_broken_or_huge_jpeg_is_refused() {
        assert!(decode(CMYK).is_none(), "CMYK");
        assert!(decode(b"\xff\xd8\xff\xe0 not really\xff\xd9").is_none());
        for jpeg in [CANVAS, PROGRESSIVE, GREY] {
            assert!(decode(&jpeg[..jpeg.len() - 40]).is_none(), "cut off");
            // Without the tables its data needs.
            for table in [0xC4, 0xDB] {
                let bare = without(jpeg, table);
                assert!(jpeg_header(&bare).is_some() && decode(&bare).is_none());
            }
            // A header that claims more pixels than fit: 17 GB at the most.
            assert!(decode(&sized(jpeg, 65_535, 65_535)).is_none());
            assert!(decode(&sized(jpeg, 0, 54)).is_none());
        }
        // The tallest slide fits as pixels, but not with all the coefficients of a progressive
        // JPEG beside them; an A4 page does.
        let held = |w, h| jpeg_header(&sized(PROGRESSIVE, w, h)).unwrap().held as usize;
        const { assert!(1654 * 13_248 * 4 < DECODE_BYTES_MAX) };
        assert!(1654 * 13_248 * 4 + held(1654, 13_248) > DECODE_BYTES_MAX);
        assert!(1654 * 2339 * 4 + held(1654, 2339) < DECODE_BYTES_MAX);
    }

    proptest! {
        /// Whatever arrives: an answer in time, never a panic of ours, and a picture only of the
        /// size its header says.
        #[test]
        fn any_bytes_get_an_answer(
            which in 0usize..3,
            edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..12),
            cut in prop::option::of(any::<prop::sample::Index>()),
        ) {
            let mut bytes = [CANVAS, PROGRESSIVE, GREY][which].to_vec();
            for (at, value) in edits {
                let at = at.index(bytes.len());
                bytes[at] = value;
            }
            if let Some(at) = cut {
                let end = bytes.split_off(bytes.len() - 2);
                bytes.truncate(at.index(bytes.len()));
                bytes.extend(end);
            }
            if let Some(p) = decode(&bytes) {
                prop_assert_eq!(super::super::size(&bytes), Some((p.width, p.height)));
                prop_assert_eq!(p.rgba.len(), p.width as usize * p.height as usize * 4);
                prop_assert!(p.rgba.len() <= DECODE_BYTES_MAX);
            }
        }
    }
}
