//! The images export (Bild, PNG): 200 dpi, an A4 page 1654 × 2339 pixels, the colours of the
//! light set as the handwriting PDF draws them, one PNG for one page and a zip of PNGs for
//! several, an endless page as one tall image, a cancel between bands.
#![cfg(feature = "pdf")]

use std::collections::BTreeMap;

use paigares_export::ExportError;
use paigares_export::bundle::{Bundle, Words};
use paigares_export::images::png_export;
use paigares_export::ink::InkLine;
use paigares_export::sheet::{self, A4_HEIGHT, GRID_STEP, InkPage, PAGE_WIDTH, light};
use paigares_ink::{Colour, HighlighterId, InkId, Point, Stroke, Tool};
use paigares_model::ops::{PageBackground, PageRect, Paper};
use paigares_model::{CancelToken, DocId, Hash, Id, PaperFormat, PaperPattern};

/// Pixels per page unit at 200 dpi.
fn s() -> f32 {
    sheet::px_per_unit(200.0)
}

fn line(tool: Tool, colour: Colour, width: u16, a: (f32, f32), b: (f32, f32)) -> InkLine {
    let mut st = Stroke::new(tool, colour, width);
    st.channels.pressure = true;
    st.channels.time = true;
    st.points = (0..30)
        .map(|i| {
            let t = i as f32 / 29.0;
            Point {
                x: ((a.0 + (b.0 - a.0) * t) * 20.0) as i32,
                y: ((a.1 + (b.1 - a.1) * t) * 20.0) as i32,
                pressure: 512,
                t: i * 16,
                ..Point::default()
            }
        })
        .collect();
    InkLine {
        stroke: st,
        xf: None,
        colour,
        width: None,
    }
}

fn black(a: (f32, f32), b: (f32, f32)) -> InkLine {
    line(Tool::Ballpoint, Colour::Ink(InkId::Ink), 1200, a, b)
}

fn page(n: u32, lines: Vec<InkLine>, background: Option<PageBackground>) -> InkPage {
    let ink_bottom = lines
        .iter()
        .flat_map(|l| l.stroke.points.iter().map(|p| p.y as f32 / 20.0))
        .fold(0.0f32, f32::max);
    InkPage {
        id: DocId(Id::from_u128(u128::from(n))),
        number: n,
        ink_bottom,
        background,
        lines,
    }
}

fn bundle(pattern: PaperPattern, format: PaperFormat, pages: Vec<InkPage>) -> Bundle {
    Bundle {
        paper: Paper { pattern, format },
        pages,
        words: Words::De,
        ..Bundle::default()
    }
}

/// A decoded PNG: size and RGB pixels.
struct Img {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

impl Img {
    fn of(png: &[u8]) -> Img {
        let p = paigares_export::picture::decode(png).expect("a PNG");
        Img {
            w: p.width,
            h: p.height,
            rgba: p.rgba,
        }
    }
    /// The pixel at page point (x, y) in units.
    fn at(&self, x: f32, y: f32) -> [u8; 3] {
        let (px, py) = ((x * s()) as u32, (y * s()) as u32);
        let i = ((py.min(self.h - 1) * self.w + px.min(self.w - 1)) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }
    fn dark(&self, x: f32, y: f32) -> bool {
        self.at(x, y).iter().all(|&c| c < 90)
    }
}

fn png(b: &Bundle) -> Vec<u8> {
    png_export(b, &CancelToken::new(), &mut |_| {}).expect("an export")
}

#[test]
fn an_a4_page_is_1654_by_2339_pixels_with_paper_ink_and_highlighter() {
    let mut marker = line(
        Tool::Highlighter,
        Colour::Highlighter(HighlighterId::Yellow),
        2000,
        (50.0, 600.0),
        (750.0, 600.0),
    );
    marker.stroke.tool = Tool::Highlighter;
    let b = bundle(
        PaperPattern::Grid,
        PaperFormat::A4,
        vec![page(
            3,
            vec![
                marker,
                black((100.0, 200.0), (500.0, 200.0)),
                line(
                    Tool::Ballpoint,
                    Colour::Ink(InkId::Blue),
                    1200,
                    (100.0, 400.0),
                    (500.0, 400.0),
                ),
            ],
            None,
        )],
    );
    let bytes = png(&b);
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "one page is one PNG"
    );
    let img = Img::of(&bytes);
    assert_eq!((img.w, img.h), (1654, 2339));
    // Paper in the middle of a grid cell, the rule on its line.
    let cell = GRID_STEP / 2.0;
    assert_eq!(
        img.at(cell + GRID_STEP * 10.0, cell + GRID_STEP * 50.0),
        light::PAPER
    );
    let rule_y = (GRID_STEP * 50.0 * s() - 0.5).round() as u32;
    let x = ((cell + GRID_STEP * 10.0) * s()) as u32;
    let i = ((rule_y * img.w + x) * 4) as usize;
    assert_eq!(
        &img.rgba[i..i + 3],
        &light::RULE_MINOR,
        "a grid rule is one pixel"
    );
    // The ink in its light colour.
    assert!(img.dark(300.0, 200.0), "black: {:?}", img.at(300.0, 200.0));
    let blue = img.at(300.0, 400.0);
    assert_eq!(blue, [0x1d, 0x4f, 0xb8], "blue ink");
    // The highlighter multiplied on the paper: #ffd83d at 79 %.
    let hl = img.at(650.0, 600.0);
    assert!(
        hl[0] > 230 && (200..230).contains(&hl[1]) && hl[2] < 100,
        "highlighter: {hl:?}"
    );
}

#[test]
fn several_pages_are_a_zip_of_pngs_named_by_page() {
    let b = bundle(
        PaperPattern::Lined,
        PaperFormat::A4,
        vec![
            page(2, vec![black((100.0, 200.0), (500.0, 200.0))], None),
            page(5, vec![], None),
            page(12, vec![], None),
        ],
    );
    let mut seen = Vec::new();
    let zip = png_export(&b, &CancelToken::new(), &mut |n| seen.push(n)).unwrap();
    assert_eq!(seen, vec![1, 2, 3]);
    assert!(zip.starts_with(b"PK\x03\x04"));
    // Stored entries: each name followed by its PNG.
    for name in ["Seite 02.png", "Seite 05.png", "Seite 12.png"] {
        let at = zip
            .windows(name.len())
            .position(|w| w == name.as_bytes())
            .unwrap_or_else(|| panic!("{name} in the zip"));
        let png = &zip[at + name.len()..];
        assert!(png.starts_with(b"\x89PNG"), "{name} is a PNG");
        let end = png.windows(8).position(|w| w == b"IEND\xaeB`\x82").unwrap() + 8;
        let img = Img::of(&png[..end]);
        assert_eq!((img.w, img.h), (1654, 2339), "{name}");
    }
    // English names follow the device language.
    let mut en = b.clone();
    en.words = Words::En;
    let zip = png(&en);
    assert!(zip.windows(11).any(|w| w == b"Page 05.png"));
}

#[test]
fn an_endless_page_is_one_tall_image_and_a_stroke_crosses_the_bands() {
    let b = bundle(
        PaperPattern::Dotted,
        PaperFormat::Endless,
        vec![page(
            1,
            vec![
                black((500.0, 1300.0), (500.0, 1500.0)),
                black((200.0, 2990.0), (260.0, 3000.0)),
            ],
            None,
        )],
    );
    let img = Img::of(&png(&b));
    assert_eq!(
        (img.w, img.h),
        sheet::pixels(PAGE_WIDTH, 3.0 * A4_HEIGHT, 200.0)
    );
    assert!(img.dark(500.0, A4_HEIGHT - 10.0), "above the band's edge");
    assert!(img.dark(500.0, A4_HEIGHT + 10.0), "below it");
    assert!(img.dark(230.0, 2995.0), "the last stroke");
}

/// The lowest strip of a highlighter just above the edge of a sheet: the image ended there.
#[test]
fn a_wide_highlighter_at_the_edge_of_a_sheet_is_whole() {
    let yellow = Colour::Highlighter(HighlighterId::Yellow);
    let marker = line(
        Tool::Highlighter,
        yellow,
        2400,
        (100.0, 1408.0),
        (900.0, 1408.0),
    );
    let b = bundle(
        PaperPattern::Blank,
        PaperFormat::Endless,
        vec![page(1, vec![marker], None)],
    );
    let img = Img::of(&png(&b));
    assert_eq!(
        (img.w, img.h),
        sheet::pixels(PAGE_WIDTH, 2.0 * A4_HEIGHT, 200.0)
    );
    let strip = img.at(500.0, A4_HEIGHT + 2.0);
    assert!(strip[2] < 200 && strip[0] > 200, "yellow: {strip:?}");
    assert_eq!(img.at(500.0, A4_HEIGHT + 20.0), light::PAPER);
}

#[test]
fn a_slide_picture_or_its_frame() {
    let bg = PageBackground {
        blob: Hash::of(b"slides.pdf"),
        page: 4,
        rect: PageRect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: 562.5,
        },
    };
    let mut slide = Vec::new();
    {
        let mut e = png::Encoder::new(&mut slide, 1654, 930);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        let rgb: Vec<u8> = (0..1654 * 930).flat_map(|_| [20u8, 40, 200]).collect();
        w.write_image_data(&rgb).unwrap();
    }
    let mut b = bundle(
        PaperPattern::Grid,
        PaperFormat::A4,
        vec![page(
            1,
            vec![black((40.0, 168.0), (300.0, 168.0))],
            Some(bg),
        )],
    );
    b.slides = BTreeMap::from([((bg.blob, bg.page), slide)]);
    let img = Img::of(&png(&b));
    assert_eq!(img.at(500.0, 300.0), [20, 40, 200], "the slide");
    assert!(img.dark(200.0, 168.0), "ink over it");
    assert_eq!(img.at(GRID_STEP * 10.5, 800.0), light::PAPER, "paper below");

    b.slides.clear();
    let img = Img::of(&png(&b));
    assert_eq!(
        img.at(200.0, 300.0),
        light::PAPER,
        "inside the frame, no rules"
    );
    let label = (440..560)
        .flat_map(|x| (270..290).map(move |y| (x as f32, y as f32)))
        .filter(|&(x, y)| img.at(x, y)[1] < 180)
        .count();
    assert!(label > 30, "the label \"Folie 4\": {label} dark pixels");
}

#[test]
fn a_slide_that_comes_as_a_jpeg_is_drawn_as_well() {
    let bg = PageBackground {
        blob: Hash::of(b"slides.pdf"),
        page: 4,
        rect: PageRect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: 562.5,
        },
    };
    let mut b = bundle(
        PaperPattern::Blank,
        PaperFormat::A4,
        vec![page(1, vec![], Some(bg))],
    );
    let jpeg = include_bytes!("fixtures/slides/canvas.jpg").to_vec();
    b.slides = BTreeMap::from([((bg.blob, bg.page), jpeg)]);
    let img = Img::of(&png(&b));
    let (blue, red) = (img.at(200.0, 140.0), img.at(200.0, 420.0));
    assert!(blue[2] > 190 && blue[0] < 30, "top left: {blue:?}");
    assert!(red[0] > 190 && red[2] < 30, "bottom left: {red:?}");
}

/// A slide over the full width is 1653.5 pixels wide: scaled to that, its text went soft and its
/// last column half transparent. On whole pixels, as on the screen, every pixel arrives as it is.
#[test]
fn a_slide_made_for_200_dpi_goes_in_pixel_by_pixel() {
    let bg = PageBackground {
        blob: Hash::of(b"slides.pdf"),
        page: 1,
        rect: PageRect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: 562.5,
        },
    };
    let (w, h) = (1654u32, 930u32);
    // Lines of one pixel, the finest a slide can have.
    let colour = |x: u32, y: u32| [(x % 2) as u8 * 255, (y % 2) as u8 * 200, 40];
    let mut slide = Vec::new();
    {
        let mut e = png::Encoder::new(&mut slide, w, h);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut out = e.write_header().unwrap();
        let rgb: Vec<u8> = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| colour(x, y)))
            .collect();
        out.write_image_data(&rgb).unwrap();
    }
    let mut b = bundle(
        PaperPattern::Blank,
        PaperFormat::A4,
        vec![page(1, vec![], Some(bg))],
    );
    b.slides = BTreeMap::from([((bg.blob, bg.page), slide)]);
    let img = Img::of(&png(&b));
    let off = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = ((y * img.w + x) * 4) as usize;
            img.rgba[i..i + 3] != colour(x, y)
        })
        .count();
    assert_eq!(off, 0, "pixels that changed");
}

/// The image of an A4 page with a US Legal slide is as tall as the slide; it ended at the A4
/// edge, without the ink and the slide below it.
#[test]
fn an_a4_page_with_a_taller_slide_shows_all_of_it() {
    let bg = PageBackground {
        blob: Hash::of(b"legal.pdf"),
        page: 1,
        rect: PageRect {
            x: 0.0,
            y: 0.0,
            w: PAGE_WIDTH,
            h: PAGE_WIDTH * 1008.0 / 612.0,
        },
    };
    let low = black((100.0, 1550.0), (500.0, 1550.0));
    let mut b = bundle(
        PaperPattern::Blank,
        PaperFormat::A4,
        vec![page(1, vec![low], Some(bg))],
    );
    let (w, h) = (1654, 2723);
    let mut slide = Vec::new();
    {
        let mut e = png::Encoder::new(&mut slide, w, h);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut out = e.write_header().unwrap();
        out.write_image_data(&[20, 40, 200].repeat((w * h) as usize))
            .unwrap();
    }
    b.slides = BTreeMap::from([((bg.blob, bg.page), slide)]);
    let bytes = png(&b);
    let img = Img::of(&bytes);
    assert_eq!((img.w, img.h), (w, h));
    assert!(img.dark(300.0, 1550.0), "ink below the A4 edge");
    assert_eq!(img.at(700.0, 1600.0), [20, 40, 200], "the slide there");
    b.pages[0].lines.clear();
    assert!(bytes != png(&b), "the stroke is in the file");
}

#[test]
fn a_cancel_stops_the_export() {
    let b = bundle(
        PaperPattern::Grid,
        PaperFormat::A4,
        vec![page(1, vec![], None), page(2, vec![], None)],
    );
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(matches!(
        png_export(&b, &cancel, &mut |_| {}),
        Err(ExportError::Cancelled)
    ));
}
