//! Images on a page: a PNG, JPEG or WebP file the person adds with "+" › Bild… or drops on a
//! page (docs/screens/editor.md, "Placing an image"; ADR-0051).
//!
//! An image is one item of kind `photo` in the page's `items` map (plan, "Datenmodell und
//! Speicher"), keyed by its [`ItemId`]: `processed` is the file's blob, unchanged; there is no
//! `original`, no `quad` (the whole image), no `filter` and no `mask`. Every item carries its
//! place on the page, `x`, `y`, `w`, `h` in page units, and `z`, a string that orders the items
//! of a page (bytewise, ties by id); all items lie under the ink.
//!
//! The core never decodes an image, as it never parses a PDF (ADR-0041): the file comes in
//! through the app's native side (a drop, or the file dialog `image.choose`), the core checks
//! that it starts like a PNG, JPEG or WebP file and is at most [`IMAGE_BYTES_MAX`] bytes, and
//! the UI decodes it (it has to, to show it) and reports its size in pixels.

use serde::{Deserialize, Serialize};

use crate::hash::Hash;
use crate::id::{DocId, ItemId, SessionId};
use crate::ops::{NewPage, PageRect, UndoState};
use crate::pdf::FileToken;

/// Most bytes of one image file: 20 MiB, more than a phone photo or a screenshot needs.
pub const IMAGE_BYTES_MAX: u64 = 20 * 1024 * 1024;

/// Most pixels on either side of an image, as the UI reports them.
pub const IMAGE_SIDE_PX_MAX: u32 = 32_768;

/// Smallest side of an image on the page: 10 mm in page units (a page is 210 mm and 1000 units
/// wide), the floor of the corner handles.
pub const IMAGE_SIDE_MIN: f32 = 1000.0 * 10.0 / 210.0;

/// Most items on one page (architecture §6.2, the server's limit).
pub const ITEMS_MAX: usize = 500;

/// What a granted file is, by its first bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum FileKind {
    /// `%PDF-` within the first KiB.
    Pdf,
    /// A PNG, JPEG or WebP file.
    Image,
}

/// One image on a page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageImage {
    /// The item.
    pub id: ItemId,
    /// The image file's BLAKE3 hash (read it with `blob.read`).
    pub blob: Hash,
    /// Where it lies on the page, in page units; the same aspect ratio as its pixels.
    pub rect: PageRect,
    /// Orders the items of a page, bytewise; the later one lies on top.
    pub z: String,
    /// Its width in pixels.
    pub w_px: u32,
    /// Its height in pixels.
    pub h_px: u32,
}

impl PageImage {
    /// Whether the place and size are ones the core stores: finite, the pixel size within
    /// [`IMAGE_SIDE_PX_MAX`], and a rectangle of at least [`IMAGE_SIDE_MIN`] on its shorter side
    /// that overlaps the page's width and lies within 100,000 units of its top.
    pub fn is_valid(&self) -> bool {
        rect_valid(self.rect)
            && (1..=IMAGE_SIDE_PX_MAX).contains(&self.w_px)
            && (1..=IMAGE_SIDE_PX_MAX).contains(&self.h_px)
            && self.z.len() <= 64
    }
}

/// See [`PageImage::is_valid`].
pub fn rect_valid(r: PageRect) -> bool {
    let finite = [r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite());
    // A little slack below the floor: a scale rounds.
    finite
        && r.w.min(r.h) >= IMAGE_SIDE_MIN * 0.99
        && r.w.max(r.h) <= 100_000.0
        && r.x < 1000.0
        && r.x + r.w > 0.0
        && r.y.abs() <= 100_000.0
}

/// Opens the system file dialog for an image (PNG, JPEG, WebP) on the calling window and grants
/// the chosen file to that window, as `pdf.choose` does for a PDF (ADR-0049): the answer
/// carries the grant, and the page never sees a path. `error.not_implemented` where there is no
/// system dialog; `error.dialog_open` while another dialog is open.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ImageChoose {}

/// Adds a granted image file to a page: the file goes into the blob store unchanged and one
/// `photo` item points at it. One undo step; later `ink.transform` and `ink.move_to_page` calls
/// with `join` join it, so the whole placement is one step (editor.md, "One undo step").
///
/// Errors: `error.file_token` (`not_found`); `error.image_invalid` (`bad_request`) for a grant
/// that is not a PNG, JPEG or WebP file; `error.image_too_large` (`payload_too_large`, params
/// `max` and `size`); `error.image_rect` (`bad_request`) for a place or size
/// [`PageImage::is_valid`] refuses; `error.too_many_items` (`payload_too_large`, param `max`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ImageInsert {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// Create the page first, at the end of this section (as for `ink.add`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_page: Option<NewPage>,
    /// The grant of a dropped or chosen file.
    pub token: FileToken,
    /// The new item's id: a UUIDv7 of the session, like a stroke's.
    pub id: ItemId,
    /// Where it goes on the page.
    pub rect: PageRect,
    /// Its width in pixels, as the UI decoded it.
    pub w_px: u32,
    /// Its height in pixels.
    pub h_px: u32,
}

/// What `image.insert` stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ImageInserted {
    /// The image as stored.
    pub image: PageImage,
    /// The session's undo state.
    pub undo: UndoState,
    /// The page is in the trash, or its section or course is.
    pub in_trash: bool,
}

/// Lists the items of a page that this version shows: its images, in drawing order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ItemList {
    /// The page.
    pub page: DocId,
}

/// The items of a page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageItems {
    /// Its images, bottom first.
    pub images: Vec<PageImage>,
}

/// The item kind of an image (plan: `photo`).
pub const KIND_PHOTO: &str = "photo";

/// Whether `bytes` start like a PNG, JPEG or WebP file.
pub fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
}

/// The `z` of an item added on top of items whose highest `z` is `top`: `candidate` (from the
/// time, so items added on two devices interleave by time) when it is higher, else `top`
/// with one more digit, which sorts after it.
pub fn z_above(top: Option<&str>, candidate: String) -> String {
    match top {
        Some(top) if candidate.as_str() <= top => format!("{top}1"),
        _ => candidate,
    }
}

/// The `z` from a time: 13 decimal digits of ms since 1970, so it sorts by time until 2286.
pub fn z_of_time(ms: u64) -> String {
    format!("{ms:013}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(rect: PageRect) -> PageImage {
        PageImage {
            id: ItemId::default(),
            blob: Hash::of(b"x"),
            rect,
            z: z_of_time(1),
            w_px: 640,
            h_px: 480,
        }
    }

    #[test]
    fn png_jpeg_and_webp_are_images_and_a_pdf_is_not() {
        assert!(is_image(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"));
        assert!(is_image(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]));
        assert!(is_image(b"RIFF\x24\0\0\0WEBPVP8 "));
        assert!(!is_image(b"%PDF-1.7"));
        assert!(!is_image(b"RIFF\x24\0\0\0WAVE"));
        assert!(!is_image(b""));
    }

    #[test]
    fn a_place_is_finite_at_least_ten_mm_and_touches_the_page() {
        let ok = PageRect {
            x: 100.0,
            y: 100.0,
            w: 600.0,
            h: 450.0,
        };
        assert!(image(ok).is_valid());
        assert!(!image(PageRect { w: 10.0, ..ok }).is_valid());
        assert!(!image(PageRect { x: f32::NAN, ..ok }).is_valid());
        assert!(!image(PageRect { x: 1000.0, ..ok }).is_valid());
        assert!(!image(PageRect { x: -700.0, ..ok }).is_valid());
        assert!(
            !PageImage {
                w_px: 0,
                ..image(ok)
            }
            .is_valid()
        );
    }

    #[test]
    fn a_new_item_lies_above_the_others() {
        assert_eq!(z_above(None, z_of_time(5)), "0000000000005");
        assert_eq!(z_above(Some("0000000000003"), z_of_time(5)), "0000000000005");
        let top = "0000000000009";
        let z = z_above(Some(top), z_of_time(5));
        assert!(z.as_str() > top);
    }
}
