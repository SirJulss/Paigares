//! The handwriting PDF: a port of 0.3's `tests/inkpdf.test.mjs` to the krilla writer.
//!
//! What 0.3 checked and still holds: the pages and their sizes (an A4 page, an endless page cut
//! into A4 sheets with a stroke across a cut on both), the metadata, ink where it was written,
//! a highlighter under the ink and see-through, pressure making a fountain line wider, the
//! paper's rules, and the speed of a page with 2,000 strokes. What changed with the rebuild:
//! a page is always 1,000 units wide (no wider endless pages), slides come as pictures the UI
//! rendered (no PDF parser, plan 19.12.2026) and a slide without its picture is a labelled
//! frame, so 0.3's tests of embedding PDF pages (encryption, broken files, rotation) have no
//! counterpart. New: cancelling, progress per page.
//!
//! The pixel checks render with poppler's `pdftoppm` where it is installed and are skipped
//! otherwise; the structure checks always run. In CI on Linux, where the workflow installs
//! poppler, a missing tool fails them.
#![cfg(feature = "pdf")]

use std::collections::BTreeMap;
use std::process::Command;

use paigares_export::ExportError;
use paigares_export::bundle::{Bundle, Words};
use paigares_export::ink::InkLine;
use paigares_export::inkpdf::{A4_H_PT, A4_W_PT, PT_PER_UNIT, ink_pdf};
use paigares_export::sheet::{A4_HEIGHT, GRID_STEP, InkPage, MARGIN_X};
use paigares_ink::{Colour, HighlighterId, InkId, Point, Stroke, Tool};
use paigares_model::ops::{PageBackground, PageRect, Paper};
use paigares_model::{CancelToken, DocId, Hash, Id, PaperFormat, PaperPattern};

/// A stroke from (x0, y0) to (x1, y1) in page units with `n` points; `pressure(t)` from 0 to 1.
fn stroke(
    tool: Tool,
    colour: Colour,
    width: u16,
    (x0, y0): (f32, f32),
    (x1, y1): (f32, f32),
    n: usize,
    pressure: impl Fn(f32) -> f32,
) -> InkLine {
    let mut s = Stroke::new(tool, colour, width);
    s.channels.pressure = true;
    s.channels.time = true;
    s.points = (0..n)
        .map(|i| {
            let t = if n > 1 {
                i as f32 / (n - 1) as f32
            } else {
                0.0
            };
            Point {
                x: ((x0 + (x1 - x0) * t) * 20.0).round() as i32,
                y: ((y0 + (y1 - y0) * t) * 20.0).round() as i32,
                pressure: (pressure(t).clamp(0.0, 1.0) * 1023.0) as u16,
                t: i as u32 * 16,
                ..Point::default()
            }
        })
        .collect();
    InkLine {
        stroke: s,
        xf: None,
        colour,
        width: None,
    }
}

fn black(width: u16, a: (f32, f32), b: (f32, f32), n: usize) -> InkLine {
    stroke(
        Tool::Ballpoint,
        Colour::Ink(InkId::Ink),
        width,
        a,
        b,
        n,
        |_| 0.5,
    )
}

fn page(n: u128, lines: Vec<InkLine>, background: Option<PageBackground>) -> InkPage {
    let ink_bottom = lines
        .iter()
        .flat_map(|l| l.stroke.points.iter().map(|p| p.y as f32 / 20.0))
        .fold(0.0f32, f32::max);
    InkPage {
        id: DocId(Id::from_u128(n)),
        number: n as u32,
        ink_bottom,
        background,
        lines,
    }
}

fn bundle(paper: Paper, pages: Vec<InkPage>) -> Bundle {
    Bundle {
        paper,
        pages,
        title: Some("Analysis, Vorlesung 8".into()),
        words: Words::De,
        ..Bundle::default()
    }
}

fn paper(pattern: PaperPattern, format: PaperFormat) -> Paper {
    Paper { pattern, format }
}

fn pdf(b: &Bundle) -> Vec<u8> {
    ink_pdf(b, &CancelToken::new(), &mut |_| {}).expect("a PDF")
}

/// The A4 page of 0.3's test: a highlighter drawn first (under the black line), a black line, a
/// red fountain line whose pressure swings, a dot, and a line that runs off the page.
fn a4_page() -> InkPage {
    let mut marker = stroke(
        Tool::Highlighter,
        Colour::Highlighter(HighlighterId::Yellow),
        2000,
        (50.0, 212.0),
        (750.0, 212.0),
        30,
        |_| 0.5,
    );
    marker.stroke.tool = Tool::Highlighter;
    page(
        1,
        vec![
            black(1200, (100.0, 200.0), (500.0, 200.0), 41),
            marker,
            stroke(
                Tool::Fountain,
                Colour::Ink(InkId::Red),
                800,
                (100.0, 500.0),
                (800.0, 500.0),
                80,
                |t| 0.5 + 0.5 * (t * 9.0).sin(),
            ),
            black(1200, (700.0, 900.0), (700.0, 900.0), 1),
            black(1200, (900.0, 1300.0), (1300.0, 1700.0), 20),
        ],
        None,
    )
}

/// An endless page with a stroke across the first cut and one on the third sheet.
fn endless_page() -> InkPage {
    page(
        2,
        vec![
            black(1000, (500.0, 1300.0), (500.0, 1500.0), 30),
            black(1000, (200.0, 2990.0), (260.0, 3000.0), 5),
        ],
        None,
    )
}

// ------------------------------------------------------------------------------------------
// Reading the PDF back

/// Whether poppler's `name` is there. Without it the checks that look at the PDF are skipped,
/// but never in CI on Linux: there they were skipped unseen until the workflow installed poppler.
fn tool(name: &str) -> bool {
    let found = Command::new(name).arg("-v").output().is_ok();
    assert!(
        found || !cfg!(target_os = "linux") || std::env::var_os("CI").is_none(),
        "{name} is missing: install poppler-utils in the lane that runs these tests"
    );
    found
}

fn tmp(name: &str, bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(name);
    std::fs::write(&file, bytes).unwrap();
    (dir, file)
}

/// What `pdfinfo` says: the page count, each page's size in pt, and its whole text.
type Info = (usize, Vec<(f32, f32)>, String);

/// Page count and page sizes in pt, by `pdfinfo`.
fn pdfinfo(bytes: &[u8]) -> Option<Info> {
    if !tool("pdfinfo") {
        return None;
    }
    let (_dir, file) = tmp("info.pdf", bytes);
    let out = Command::new("pdfinfo")
        .args(["-f", "1", "-l", "9999"])
        .arg(&file)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let count = text
        .lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .map(|v| v.trim().parse().unwrap())?;
    let sizes = text
        .lines()
        .filter(|l| l.starts_with("Page") && l.contains("size:"))
        .map(|l| {
            let v: Vec<f32> = l
                .split("size:")
                .nth(1)
                .unwrap()
                .split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect();
            (v[0], v[1])
        })
        .collect();
    Some((count, sizes, text))
}

/// A page rendered to RGB pixels.
struct Img {
    w: usize,
    h: usize,
    px: Vec<u8>,
    dpi: f32,
}

impl Img {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y.min(self.h - 1) * self.w + x.min(self.w - 1)) * 3;
        [self.px[i], self.px[i + 1], self.px[i + 2]]
    }
    /// Pixels per page unit.
    fn k(&self) -> f32 {
        PT_PER_UNIT * self.dpi / 72.0
    }
    /// The pixel of the page point (x, y) in units, on a sheet starting at `top`.
    fn unit(&self, x: f32, y: f32) -> (usize, usize) {
        ((x * self.k()) as usize, (y * self.k()) as usize)
    }
    fn near(&self, x: f32, y: f32) -> Vec<[u8; 3]> {
        let (cx, cy) = self.unit(x, y);
        let mut out = Vec::new();
        for j in cy.saturating_sub(1)..=cy + 1 {
            for i in cx.saturating_sub(1)..=cx + 1 {
                out.push(self.at(i, j));
            }
        }
        out
    }
    fn rgb(&self, x: f32, y: f32) -> [u8; 3] {
        let n = self.near(x, y);
        let mut s = [0u32; 3];
        for p in &n {
            for c in 0..3 {
                s[c] += u32::from(p[c]);
            }
        }
        s.map(|v| (v / n.len() as u32) as u8)
    }
    fn dark(&self, x: f32, y: f32) -> bool {
        self.near(x, y)
            .iter()
            .any(|p| *p.iter().max().unwrap() < 90)
    }
    /// Paper and nothing else around the point (the paper is #fffdf8).
    fn blank(&self, x: f32, y: f32) -> bool {
        self.near(x, y)
            .iter()
            .all(|p| *p.iter().min().unwrap() > 240)
    }
    /// Mean darkness (255 - green) of row `y` (pixels) over `[x0, x1)`.
    fn row_ink(&self, y: usize, x0: usize, x1: usize) -> f32 {
        (x0..x1)
            .map(|x| 255.0 - f32::from(self.at(x, y)[1]))
            .sum::<f32>()
            / (x1 - x0) as f32
    }
}

/// Page `page` (from 1) at `dpi`, by `pdftoppm`; `None` without poppler.
fn render(bytes: &[u8], page: usize, dpi: u32) -> Option<Img> {
    if !tool("pdftoppm") {
        return None;
    }
    let (dir, file) = tmp("render.pdf", bytes);
    let out = dir.path().join("out");
    let status = Command::new("pdftoppm")
        .args(["-r", &dpi.to_string(), "-f", &page.to_string()])
        .args(["-l", &page.to_string(), "-singlefile"])
        .arg(&file)
        .arg(&out)
        .status()
        .ok()?;
    assert!(status.success());
    let ppm = std::fs::read(dir.path().join("out.ppm")).unwrap();
    // P6, width, height, 255, then the pixels.
    let mut fields = Vec::new();
    let mut i = 0;
    while fields.len() < 4 {
        while ppm[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while !ppm[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(String::from_utf8_lossy(&ppm[start..i]).into_owned());
    }
    assert_eq!(fields[0], "P6");
    let (w, h) = (fields[1].parse().unwrap(), fields[2].parse().unwrap());
    Some(Img {
        w,
        h,
        px: ppm[i + 1..].to_vec(),
        dpi: dpi as f32,
    })
}

fn skip(what: &str) {
    eprintln!("poppler is not installed: {what} skipped");
}

// ------------------------------------------------------------------------------------------
// Pages, sizes, metadata

#[test]
fn pages_sizes_and_metadata() {
    let a4 = bundle(paper(PaperPattern::Grid, PaperFormat::A4), vec![a4_page()]);
    let bytes = pdf(&a4);
    assert!(bytes.starts_with(b"%PDF-"));
    let endless = bundle(
        paper(PaperPattern::Lined, PaperFormat::Endless),
        vec![page(1, vec![], None), endless_page()],
    );
    let long = pdf(&endless);
    let Some((count, sizes, text)) = pdfinfo(&bytes) else {
        return skip("pdfinfo");
    };
    assert_eq!(count, 1);
    assert!(text.contains("Analysis, Vorlesung 8"), "{text}");
    assert!(text.contains("Paigares"), "{text}");
    let (count, sizes2, _) = pdfinfo(&long).unwrap();
    assert_eq!(
        count,
        1 + 3,
        "an empty endless page, then one cut into three sheets"
    );
    for (w, h) in sizes.iter().chain(&sizes2) {
        assert!(
            (w - A4_W_PT).abs() < 0.05 && (h - A4_H_PT).abs() < 0.05,
            "{w} x {h}"
        );
    }
}

#[test]
fn no_pages_still_make_a_pdf_of_one_page() {
    let b = bundle(paper(PaperPattern::Blank, PaperFormat::A4), vec![]);
    let bytes = pdf(&b);
    if let Some((count, ..)) = pdfinfo(&bytes) {
        assert_eq!(count, 1);
    }
}

// ------------------------------------------------------------------------------------------
// Ink, highlighter, paper

#[test]
fn a4_page_ink_marker_under_ink_paper_and_empty_space() {
    let bytes = pdf(&bundle(
        paper(PaperPattern::Grid, PaperFormat::A4),
        vec![a4_page()],
    ));
    let Some(img) = render(&bytes, 1, 40) else {
        return skip("rendering");
    };
    assert_eq!(img.w, (A4_W_PT * 40.0 / 72.0).ceil() as usize);
    assert!(
        img.dark(300.0, 200.0),
        "black stroke: {:?}",
        img.rgb(300.0, 200.0)
    );
    assert!(img.dark(700.0, 900.0), "a single point is a dot");
    let red = img.rgb(222.0, 500.0);
    assert!(
        red[0] > 120 && red[1] < 120 && red[2] < 120 && red[0] - red[1] > 50,
        "red pen stroke: {red:?}"
    );
    // The highlighter over paper: #ffd83d multiplied at 79 %, yellowish and see-through.
    let hl = img.rgb(650.0, 212.0);
    assert!(
        hl[0] > 215 && hl[1] > 190 && hl[2] < 150 && hl[0] - hl[2] > 60,
        "marker is yellow: {hl:?}"
    );
    // Under the black line the highlighter does not lighten it: the ink is drawn on top.
    assert!(img.dark(300.0, 200.0));
    let cell = GRID_STEP / 2.0;
    assert!(
        img.blank(cell + GRID_STEP * 8.0, cell + GRID_STEP * 30.0),
        "empty grid cell"
    );
    assert!(
        img.blank(cell + GRID_STEP * 25.0, cell + GRID_STEP * 40.0),
        "another one"
    );
    assert!(
        img.dark(990.0, 1390.0),
        "a stroke running off the page is drawn to the edge"
    );

    // Pressure makes the fountain line wider: at 150 dpi, across the line at its thick and its
    // thin place.
    let fine = render(&bytes, 1, 150).unwrap();
    let across = |x: f32| {
        let (px, _) = fine.unit(x, 0.0);
        let (_, y0) = fine.unit(0.0, 470.0);
        let (_, y1) = fine.unit(0.0, 530.0);
        (y0..y1)
            .map(|y| {
                let [r, g, _] = fine.at(px, y);
                f32::from(r.saturating_sub(g)) / 120.0
            })
            .sum::<f32>()
    };
    // sin(9 t) is 1 at t = 0.1745 (x = 222) and -1 at t = 0.5236 (x = 467).
    let (thick, thin) = (across(222.0), across(467.0));
    assert!(
        thick > 1.5 * thin && thin > 0.5,
        "pressure: {thick} vs {thin} px"
    );

    // The grid: at 100 dpi a rule is visibly grey, the middle of a cell is not.
    let hi = render(&bytes, 1, 100).unwrap();
    let (_, gy) = hi.unit(0.0, GRID_STEP * 20.0);
    let (_, cy) = hi.unit(0.0, GRID_STEP * 20.5);
    let on = [gy - 1, gy, gy + 1]
        .iter()
        .map(|&y| hi.row_ink(y, 300, 500))
        .fold(0.0, f32::max);
    let off = hi.row_ink(cy, 300, 500);
    assert!(
        on > 3.0 && off < 3.0 && on > off + 2.0,
        "grid rule {on} vs cell {off}"
    );
}

#[test]
fn endless_page_a4_slices_and_a_stroke_across_a_cut_is_on_both() {
    let bytes = pdf(&bundle(
        paper(PaperPattern::Lined, PaperFormat::Endless),
        vec![endless_page()],
    ));
    let Some(s1) = render(&bytes, 1, 40) else {
        return skip("rendering");
    };
    let s2 = render(&bytes, 2, 40).unwrap();
    let s3 = render(&bytes, 3, 40).unwrap();
    assert!(s1.dark(500.0, 1380.0), "end of sheet 1");
    assert!(s2.dark(500.0, 1450.0 - A4_HEIGHT), "start of sheet 2");
    assert!(
        s2.blank(530.0, 1625.0 - A4_HEIGHT),
        "below the stroke on sheet 2"
    );
    assert!(
        s3.dark(230.0, 2995.0 - 2.0 * A4_HEIGHT),
        "last stroke on sheet 3"
    );
    // Ruled paper: the margin line at 25 mm is darker than the paper beside it.
    let lined = render(&bytes, 2, 72).unwrap();
    let (mx, my) = lined.unit(MARGIN_X, 725.0);
    let grey = |x: usize| 255 - i32::from(lined.at(x, my)[1]);
    let line = grey(mx - 1).max(grey(mx)).max(grey(mx + 1));
    assert!(line > 8 && grey(mx + 20) < 3, "margin line {line}");
}

/// A highlighter 24 units wide just above the edge of a sheet: its centre line stays on the first
/// sheet, its lowest strip reaches the second. The strip was cut off.
#[test]
fn a_wide_highlighter_at_the_edge_of_a_sheet_is_whole() {
    let at = |y: f32| {
        let marker = stroke(
            Tool::Highlighter,
            Colour::Highlighter(HighlighterId::Yellow),
            2400,
            (100.0, y),
            (900.0, y),
            30,
            |_| 0.5,
        );
        pdf(&bundle(
            paper(PaperPattern::Blank, PaperFormat::Endless),
            vec![page(1, vec![marker], None)],
        ))
    };
    let (cut, above) = (at(1408.0), at(1400.0));
    let (Some((sheets, ..)), Some((one, ..))) = (pdfinfo(&cut), pdfinfo(&above)) else {
        return skip("pdfinfo");
    };
    assert_eq!(
        (sheets, one),
        (2, 1),
        "sheets with the marker at 1408 and at 1400"
    );
    let img = render(&cut, 2, 100).expect("poppler is there");
    let strip = img.rgb(500.0, 1.5);
    assert!(strip[2] < 200 && strip[0] > 200, "yellow: {strip:?}");
    assert!(img.blank(500.0, 40.0), "paper below it");
}

#[test]
fn every_paper_pattern_draws_its_marks() {
    for (pattern, step) in [
        (PaperPattern::Grid, GRID_STEP),
        (PaperPattern::Lined, 8.0 / 0.21),
        (PaperPattern::Dotted, GRID_STEP),
    ] {
        let bytes = pdf(&bundle(
            paper(pattern, PaperFormat::A4),
            vec![page(1, vec![], None)],
        ));
        let Some(img) = render(&bytes, 1, 100) else {
            return skip("rendering");
        };
        // Some row carries the pattern; the paper between rows, inside a cell, is blank (the
        // paper itself, #fffdf8, has a darkness of 2).
        let marked = (0..img.h).any(|y| img.row_ink(y, 0, img.w) > 4.0);
        assert!(marked, "{pattern:?} has marks");
        let (_, between) = img.unit(0.0, step * 10.5);
        let (x0, _) = img.unit(GRID_STEP * 30.0 + 4.0, 0.0);
        let (x1, _) = img.unit(GRID_STEP * 31.0 - 4.0, 0.0);
        let off = img.row_ink(between, x0, x1);
        assert!(off < 2.5, "{pattern:?} between rows: {off}");
    }
    let bytes = pdf(&bundle(
        paper(PaperPattern::Blank, PaperFormat::A4),
        vec![page(1, vec![], None)],
    ));
    if let Some(img) = render(&bytes, 1, 72) {
        assert!(
            (0..img.h).all(|y| img.row_ink(y, 0, img.w) < 3.0),
            "blank paper"
        );
    }
}

// ------------------------------------------------------------------------------------------
// Slides

/// A slide over the full width at the top, 16:9.
fn slide_bg() -> PageBackground {
    PageBackground {
        blob: Hash::of(b"slides.pdf"),
        page: 3,
        rect: PageRect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: 562.5,
        },
    }
}

/// A PNG of `w` × `h` pixels: blue with a magenta square in the top right corner.
fn slide_png(w: u32, h: u32) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let corner = x > w * 8 / 10 && y < h * 2 / 10;
            rgb.extend_from_slice(if corner {
                &[230, 0, 230]
            } else {
                &[20, 40, 200]
            });
        }
    }
    png_rgb(w, h, &rgb)
}

/// A minimal PNG encoder for the fixture: stored deflate blocks, no compression.
fn png_rgb(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&paigares_export::zip::crc32(&c).to_be_bytes());
    }
    let mut raw = Vec::new();
    for row in rgb.chunks((w * 3) as usize) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + u32::from(v)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[test]
fn a_slide_picture_lies_under_the_ink_and_paper_shows_below_it() {
    let bg = slide_bg();
    let ink = black(1200, (40.0, 168.0), (300.0, 168.0), 20);
    let mut b = bundle(
        paper(PaperPattern::Grid, PaperFormat::A4),
        vec![page(1, vec![ink], Some(bg))],
    );
    b.slides = BTreeMap::from([((bg.blob, bg.page), slide_png(1654, 930))]);
    let bytes = pdf(&b);
    let Some(img) = render(&bytes, 1, 40) else {
        return skip("rendering");
    };
    assert!(img.dark(200.0, 168.0), "ink over the slide");
    let blue = img.rgb(200.0, 300.0);
    assert!(
        blue[2] > 160 && blue[0] < 80 && blue[1] < 90,
        "the slide: {blue:?}"
    );
    let magenta = img.rgb(950.0, 50.0);
    assert!(
        magenta[0] > 180 && magenta[1] < 80 && magenta[2] > 180,
        "its top right corner: {magenta:?}"
    );
    let cell = GRID_STEP / 2.0;
    assert!(
        img.blank(cell + GRID_STEP * 10.0, cell + GRID_STEP * 40.0),
        "paper below"
    );
}

/// A JPEG from a canvas, 96 × 54 pixels: blue, white, red and black quarters.
const SLIDE_JPEG: &[u8] = include_bytes!("fixtures/slides/canvas.jpg");

/// A scan as a JPEG is a seventh of its PNG: decoded into the PDF it would be larger than both.
#[test]
fn a_slide_that_comes_as_a_jpeg_goes_into_the_pdf_as_it_is() {
    let bg = slide_bg();
    let mut b = bundle(
        paper(PaperPattern::Blank, PaperFormat::A4),
        vec![page(1, vec![], Some(bg))],
    );
    b.slides = BTreeMap::from([((bg.blob, bg.page), SLIDE_JPEG.to_vec())]);
    let bytes = pdf(&b);
    assert!(
        bytes.windows(SLIDE_JPEG.len()).any(|w| w == SLIDE_JPEG),
        "the JPEG's bytes"
    );
    let Some(img) = render(&bytes, 1, 40) else {
        return skip("rendering");
    };
    let (blue, red) = (img.rgb(200.0, 140.0), img.rgb(200.0, 420.0));
    assert!(blue[2] > 160 && blue[0] < 80, "top left: {blue:?}");
    assert!(red[0] > 160 && red[2] < 80, "bottom left: {red:?}");
    assert!(img.dark(800.0, 420.0), "bottom right");
}

#[test]
fn a_slide_without_its_picture_is_a_labelled_frame() {
    let bg = slide_bg();
    let b = bundle(
        paper(PaperPattern::Blank, PaperFormat::A4),
        vec![page(1, vec![], Some(bg))],
    );
    let bytes = pdf(&b);
    // A broken picture is no picture either.
    let mut broken = b.clone();
    broken.slides = BTreeMap::from([((bg.blob, bg.page), b"\x89PNG not really".to_vec())]);
    let bytes2 = pdf(&broken);
    for bytes in [bytes, bytes2] {
        let Some(img) = render(&bytes, 1, 100) else {
            return skip("rendering");
        };
        // The frame's edge is grey, its inside paper, the label "Folie 3" dark grey in the
        // middle.
        let (_, top) = img.unit(0.0, 0.0);
        let (_, mid) = img.unit(0.0, 281.0);
        let (lx, _) = img.unit(430.0, 0.0);
        let (rx, _) = img.unit(570.0, 0.0);
        assert!(img.row_ink(top, 0, img.w) > 30.0, "the frame's top edge");
        let label: f32 = (mid - 4..mid + 4).map(|y| img.row_ink(y, lx, rx)).sum();
        assert!(label > 40.0, "the label: {label}");
        assert!(img.blank(200.0, 150.0), "inside the frame");
        assert!(img.blank(200.0, 800.0), "below it");
    }
}

/// A US Legal slide on an A4 page: the PDF page is as tall as the slide. It ended at the A4 edge,
/// so ink and slide below it were missing from the file.
#[test]
fn an_a4_page_with_a_taller_slide_shows_all_of_it() {
    let bg = PageBackground {
        rect: PageRect {
            h: 1000.0 * 1008.0 / 612.0,
            ..slide_bg().rect
        },
        ..slide_bg()
    };
    let low = black(1200, (100.0, 1550.0), (500.0, 1550.0), 20);
    let mut b = bundle(
        paper(PaperPattern::Blank, PaperFormat::A4),
        vec![page(1, vec![low], Some(bg)), page(2, vec![], None)],
    );
    b.slides = BTreeMap::from([((bg.blob, bg.page), slide_png(1654, 2724))]);
    let with = pdf(&b);
    b.pages[0].lines.clear();
    assert!(
        with != pdf(&b),
        "the stroke below the A4 edge is in the file"
    );
    let Some((count, sizes, _)) = pdfinfo(&with) else {
        return skip("pdfinfo");
    };
    assert_eq!(count, 2);
    assert!((sizes[0].0 - A4_W_PT).abs() < 0.1);
    assert!(
        (sizes[0].1 - bg.rect.h * PT_PER_UNIT).abs() < 0.1,
        "{sizes:?}"
    );
    assert!((sizes[1].1 - A4_H_PT).abs() < 0.1, "the next page is A4");
    let img = render(&with, 1, 40).expect("poppler is there");
    assert!(img.dark(300.0, 1550.0), "ink below the A4 edge");
    let blue = img.rgb(700.0, 1600.0);
    assert!(blue[2] > 160 && blue[0] < 80, "the slide there: {blue:?}");
}

// ------------------------------------------------------------------------------------------
// Job

#[test]
fn progress_per_page_and_cancel() {
    let b = bundle(
        paper(PaperPattern::Lined, PaperFormat::Endless),
        vec![a4_page(), endless_page(), page(3, vec![], None)],
    );
    let mut seen = Vec::new();
    ink_pdf(&b, &CancelToken::new(), &mut |n| seen.push(n)).unwrap();
    assert_eq!(seen, vec![1, 2, 3]);
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(matches!(
        ink_pdf(&b, &cancel, &mut |_| {}),
        Err(ExportError::Cancelled)
    ));
}

#[test]
fn two_thousand_strokes_of_80_points_on_one_page() {
    let tools = [
        Tool::Fountain,
        Tool::Ballpoint,
        Tool::Pencil,
        Tool::Highlighter,
    ];
    let mut lines = Vec::new();
    for s in 0..2000u32 {
        let x0 = 40.0 + (s % 40) as f32 * 23.0;
        let y0 = 40.0 + (s / 40) as f32 * 27.0;
        let tool = tools[s as usize % tools.len()];
        let colour = if tool == Tool::Highlighter {
            Colour::Highlighter(HighlighterId::Green)
        } else {
            Colour::Ink(InkId::Blue)
        };
        let mut line = stroke(tool, colour, 180, (0.0, 0.0), (0.0, 0.0), 80, |_| 0.5);
        for (i, p) in line.stroke.points.iter_mut().enumerate() {
            let f = i as f32;
            p.x = ((x0 + f * 0.25 + 7.0 * (f / 4.0 + s as f32).sin()) * 20.0) as i32;
            p.y = ((y0 + 9.0 * (f / 6.0 + s as f32).cos()) * 20.0) as i32;
            p.pressure = ((0.5 + 0.45 * (f / 9.0 + s as f32).sin()) * 1023.0) as u16;
        }
        lines.push(line);
    }
    let b = bundle(
        paper(PaperPattern::Dotted, PaperFormat::A4),
        vec![page(1, lines, None)],
    );
    let t0 = std::time::Instant::now();
    let bytes = pdf(&b);
    let ms = t0.elapsed().as_millis();
    // 0.3 took under 2 s in node; an unoptimised test build gets four times as long.
    let budget = if cfg!(debug_assertions) { 8000 } else { 2000 };
    assert!(ms < budget, "{ms} ms");
    // Coordinates have two decimals. With every digit of an f32 this page took 9.0 MB,
    // now 6.5.
    let size = bytes.len();
    assert!(size < 7_500_000, "{size} bytes");
    if let Some((count, ..)) = pdfinfo(&bytes) {
        assert_eq!(count, 1);
    }
}
