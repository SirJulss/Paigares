//! The pages of the handwriting exports (Handschrift-PDF and PNG): what one page of the section
//! holds, how it is cut into A4 sheets, and the paper under the ink, by the same rules as the
//! screen (`packages/ink/src/render/paper.ts`) in the light set every export uses (plan,
//! "Exporte nutzen den hellen Satz"). Both writers draw from here, so the PDF and the images
//! agree to the pixel on where a rule or a slide sits.
//!
//! Units are page units: a page is [`PAGE_WIDTH`] wide (A4: 210 mm), y grows downwards.

use paigares_model::export::SLIDE_WIDTH_MAX;
use paigares_model::ops::{PageBackground, PageRect};
use paigares_model::{DocId, PaperFormat, PaperPattern};

use crate::ink::{self, InkLine};

/// Width of every page in units (210 mm).
pub const PAGE_WIDTH: f32 = 1000.0;
/// Height of an A4 page in units (297 mm).
pub const A4_HEIGHT: f32 = PAGE_WIDTH * 297.0 / 210.0;
/// Millimetres per unit.
pub const MM_PER_UNIT: f32 = 210.0 / PAGE_WIDTH;
/// 5 mm: the grid and the distance of dots (23.81 units).
pub const GRID_STEP: f32 = 5.0 / MM_PER_UNIT;
/// 8 mm: the distance of ruled lines (38.10 units).
pub const LINE_STEP: f32 = 8.0 / MM_PER_UNIT;
/// The margin line of ruled paper, 25 mm from the left edge.
pub const MARGIN_X: f32 = 25.0 / MM_PER_UNIT;
/// Ruled paper leaves this many line distances free at the top of an A4 page.
const LINED_TOP: i32 = 3;
/// Radius of a dot (0.2 mm).
pub const DOT_RADIUS: f32 = 0.2 / MM_PER_UNIT;
/// Width of a rule: 0.126 mm, as 0.3 printed it (0.35 pt), one pixel at 200 dpi. The screen
/// draws one device pixel at every zoom, which has no size on paper.
pub const RULE_WIDTH: f32 = 0.6;
/// How far a slide may reach over the edge of a sheet of an endless page, or over an A4 page,
/// without more paper for it: 1 % of A4, 3 mm. A PDF page of 595 × 842 pt is 0.06 % taller than
/// A4 as `slide_backgrounds` rounds it, and every such slide got a second, empty sheet.
const SLIDE_OVERRUN: f32 = A4_HEIGHT / 100.0;
/// The tallest page a PDF may have: 14,400 pt (ISO 32000-1, annex C.2), in units.
const PDF_PAGE_MAX: f32 = 14_400.0 * PAGE_WIDTH / 595.2756;

/// An sRGB colour.
pub type Rgb = [u8; 3];

/// The light paper set (`packages/design/generated/themes.json`, `papers.light.tokens`).
pub mod light {
    use super::Rgb;
    /// `paper`.
    pub const PAPER: Rgb = [0xff, 0xfd, 0xf8];
    /// `rule-minor`: the grid.
    pub const RULE_MINOR: Rgb = [0xe8, 0xe7, 0xe4];
    /// `rule-major`: ruled lines.
    pub const RULE_MAJOR: Rgb = [0xd6, 0xd6, 0xd5];
    /// `rule-margin`: the margin line of ruled paper.
    pub const RULE_MARGIN: Rgb = [0xc6, 0xc7, 0xc7];
    /// `rule-dot`: dots.
    pub const RULE_DOT: Rgb = [0xc4, 0xc5, 0xc5];
    /// The frame of a slide whose picture is missing (`luma(170)`, as in the study PDF).
    pub const FRAME: Rgb = [0xaa, 0xaa, 0xaa];
    /// Its label (`luma(110)`).
    pub const FRAME_LABEL: Rgb = [0x6e, 0x6e, 0x6e];
}

/// One page of the section as the handwriting exports draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct InkPage {
    /// The page.
    pub id: DocId,
    /// Its number in the section, from 1 ("Seite 3").
    pub number: u32,
    /// The lowest point of its ink in units after transforms (`PageSummary::ink_bottom`).
    pub ink_bottom: f32,
    /// Its slide, if it has one.
    pub background: Option<PageBackground>,
    /// Its strokes in the order they were written; highlighters are drawn first.
    pub lines: Vec<InkLine>,
}

impl InkPage {
    /// How tall the page is drawn: an A4 page is A4, or as tall as its slide when that is
    /// taller, as on the screen; an endless page reaches as far as its ink and its slide, in
    /// whole A4 heights, at least one. A slide that is a little taller than its paper
    /// ([`SLIDE_OVERRUN`]) does not count as taller, unless there is ink at its lower edge.
    pub fn height(&self, format: PaperFormat) -> f32 {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        let slide = finite(self.background.map_or(0.0, |b| b.rect.y + b.rect.h));
        let ink = self.painted_bottom();
        let max = SHEETS_MAX as f32 * A4_HEIGHT;
        match format {
            PaperFormat::A4 if slide <= A4_HEIGHT + SLIDE_OVERRUN && ink <= A4_HEIGHT => A4_HEIGHT,
            PaperFormat::A4 => slide.clamp(A4_HEIGHT, max),
            PaperFormat::Endless => {
                let bottom = ink.max(slide - SLIDE_OVERRUN);
                ((bottom / A4_HEIGHT).ceil() * A4_HEIGHT).clamp(A4_HEIGHT, max)
            }
        }
    }

    /// The lowest point the ink reaches with the width of the pen, in units. `ink_bottom` knows
    /// only the centre lines, and a highlighter is 24 units wide: just above the edge of a sheet
    /// it lost its lowest strip. Only strokes that may reach over the next edge are outlined.
    fn painted_bottom(&self) -> f32 {
        let centre = if self.ink_bottom.is_finite() {
            self.ink_bottom
        } else {
            0.0
        };
        let edge = ((centre / A4_HEIGHT).floor() + 1.0) * A4_HEIGHT;
        self.lines
            .iter()
            .filter(|l| ink::bounds(l).y1 > f64::from(edge))
            .flat_map(ink::polygon)
            .map(|(_, y)| y as f32)
            .filter(|y| y.is_finite())
            .fold(centre, f32::max)
    }
}

/// Most A4 sheets one endless page is cut into (a page 1,000 A4 heights tall is a broken page,
/// not a lecture).
pub const SHEETS_MAX: u32 = 1000;

/// One sheet of the PDF: a band of a page, or all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// The page's index in the list given to [`sheets`].
    pub page: usize,
    /// Its top edge on the page, in units.
    pub top: f32,
    /// Its height in units: A4, but for an A4 page as tall as its slide.
    pub height: f32,
}

impl Sheet {
    /// The band of the page it shows.
    pub fn rect(&self) -> PageRect {
        PageRect {
            x: 0.0,
            y: self.top,
            w: PAGE_WIDTH,
            h: self.height,
        }
    }
}

/// The sheets of `pages` in order: one per A4 page, an endless page cut into A4 heights. A page
/// taller than a PDF page may be is cut as well, whatever its paper.
pub fn sheets(format: PaperFormat, pages: &[InkPage]) -> Vec<Sheet> {
    let mut out = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        let height = page.height(format);
        if format == PaperFormat::A4 && height <= PDF_PAGE_MAX {
            out.push(Sheet {
                page: i,
                top: 0.0,
                height,
            });
            continue;
        }
        let n = (height / A4_HEIGHT - 1e-3).ceil().max(1.0) as u32;
        for k in 0..n {
            out.push(Sheet {
                page: i,
                top: k as f32 * A4_HEIGHT,
                height: A4_HEIGHT,
            });
        }
    }
    out
}

/// The paper's marks in a band of a page, in units of the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    /// Horizontal rules: y, colour.
    pub rows: Vec<(f32, Rgb)>,
    /// Vertical rules: x, colour; they run through the whole band.
    pub columns: Vec<(f32, Rgb)>,
    /// Dots: their centres, all in [`light::RULE_DOT`].
    pub dots: Vec<(f32, f32)>,
}

/// Index of the first and last mark of distance `step` inside `[from, to]`.
fn range(step: f32, from: f32, to: f32) -> (i32, i32) {
    (
        (from / step - 1e-6).ceil() as i32,
        (to / step + 1e-6).floor() as i32,
    )
}

/// The marks of `pattern` in the band `[top, bottom]` of a page `height` units tall, as the
/// screen draws them: the pattern starts at the page's top edge; on A4 the grid leaves out the
/// top edge itself and ruled paper its first three lines.
pub fn marks(
    pattern: PaperPattern,
    format: PaperFormat,
    height: f32,
    top: f32,
    bottom: f32,
) -> Marks {
    let mut m = Marks::default();
    let a4 = format == PaperFormat::A4;
    let bottom = bottom.min(height);
    match pattern {
        PaperPattern::Blank => {}
        PaperPattern::Grid => {
            let (r0, r1) = range(GRID_STEP, top, bottom);
            for i in r0.max(1)..=r1 {
                let y = i as f32 * GRID_STEP;
                if y < height {
                    m.rows.push((y, light::RULE_MINOR));
                }
            }
            let (_, c1) = range(GRID_STEP, 0.0, PAGE_WIDTH);
            for i in 1..=c1 {
                let x = i as f32 * GRID_STEP;
                if x < PAGE_WIDTH {
                    m.columns.push((x, light::RULE_MINOR));
                }
            }
        }
        PaperPattern::Lined => {
            let (r0, r1) = range(LINE_STEP, top, bottom);
            let first = if a4 { LINED_TOP } else { 1 };
            for i in r0.max(first)..=r1 {
                let y = i as f32 * LINE_STEP;
                if y < height {
                    m.rows.push((y, light::RULE_MAJOR));
                }
            }
            m.columns.push((MARGIN_X, light::RULE_MARGIN));
        }
        PaperPattern::Dotted => {
            let (r0, r1) = range(GRID_STEP, top - DOT_RADIUS, bottom + DOT_RADIUS);
            let (_, c1) = range(GRID_STEP, 0.0, PAGE_WIDTH);
            for j in r0.max(1)..=r1 {
                let y = j as f32 * GRID_STEP;
                if y >= height {
                    continue;
                }
                for i in 1..=c1 {
                    let x = i as f32 * GRID_STEP;
                    if x < PAGE_WIDTH {
                        m.dots.push((x, y));
                    }
                }
            }
        }
    }
    m
}

/// The size in pixels of a band `w` × `h` units wide at `dpi`.
pub fn pixels(w: f32, h: f32, dpi: f32) -> (u32, u32) {
    let px = dpi / 25.4 * MM_PER_UNIT;
    ((w * px).round() as u32, (h * px).round() as u32)
}

/// Pixels per unit at `dpi`.
pub fn px_per_unit(dpi: f32) -> f32 {
    dpi / 25.4 * MM_PER_UNIT
}

/// The width in pixels a slide drawn into `rect` has at 200 dpi, the resolution of every export
/// (plan, 20.12.2026: "Folien kommen als Bild mit 200 dpi"): 1654 px over the full page width.
pub fn slide_width(rect: PageRect) -> u32 {
    let (w, _) = pixels(rect.w.max(1.0), 1.0, 200.0);
    w.clamp(1, SLIDE_WIDTH_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_model::Hash;

    fn page(ink_bottom: f32, background: Option<PageBackground>) -> InkPage {
        InkPage {
            id: DocId(paigares_model::Id::from_u128(1)),
            number: 1,
            ink_bottom,
            background,
            lines: Vec::new(),
        }
    }

    #[test]
    fn a4_is_one_sheet_and_endless_is_cut_into_a4_heights() {
        let short = page(300.0, None);
        let long = page(A4_HEIGHT * 2.0 + 50.0, None);
        let empty = page(0.0, None);
        assert_eq!(long.height(PaperFormat::A4), A4_HEIGHT);
        assert_eq!(short.height(PaperFormat::Endless), A4_HEIGHT);
        assert_eq!(empty.height(PaperFormat::Endless), A4_HEIGHT);
        assert_eq!(long.height(PaperFormat::Endless), 3.0 * A4_HEIGHT);
        let s = sheets(PaperFormat::Endless, &[short.clone(), long.clone()]);
        assert_eq!(s.len(), 4);
        assert_eq!((s[0].page, s[0].top), (0, 0.0));
        assert_eq!((s[3].page, s[3].top), (1, 2.0 * A4_HEIGHT));
        assert_eq!(sheets(PaperFormat::A4, &[short, long]).len(), 2);
        // A slide reaching past the first sheet makes the page longer too.
        let bg = PageBackground {
            blob: Hash::from_bytes([1; 32]),
            page: 1,
            rect: PageRect {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h: 1500.0,
            },
        };
        assert_eq!(
            page(0.0, Some(bg)).height(PaperFormat::Endless),
            2.0 * A4_HEIGHT
        );
        assert_eq!(page(f32::NAN, None).height(PaperFormat::Endless), A4_HEIGHT);
        assert_eq!(
            page(1.0e30, None).height(PaperFormat::Endless),
            SHEETS_MAX as f32 * A4_HEIGHT
        );
    }

    fn slide(h: f32) -> Option<PageBackground> {
        Some(PageBackground {
            blob: Hash::from_bytes([1; 32]),
            page: 1,
            rect: PageRect {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h,
            },
        })
    }

    /// The background `pdf.import` gives a PDF page of `w` × `h` pt.
    fn imported(w: f32, h: f32) -> Option<PageBackground> {
        let size = paigares_model::pdf::PdfPageSize { w, h };
        let all = paigares_model::pdf::slide_backgrounds(Hash::from_bytes([1; 32]), &[size]);
        all.unwrap().first().copied()
    }

    /// A4 as PDFs write it is a little taller than our A4: every such slide on endless paper got
    /// a second, empty sheet.
    #[test]
    fn a_slide_a_little_taller_than_a4_stays_on_one_sheet() {
        for (w, h) in [(595.0, 842.0), (595.2, 841.92), (595.276, 841.89)] {
            for format in [PaperFormat::Endless, PaperFormat::A4] {
                let pages = [page(900.0, imported(w, h))];
                assert_eq!(pages[0].height(format), A4_HEIGHT, "{w} × {h} {format:?}");
                assert_eq!(sheets(format, &pages).len(), 1, "{w} × {h} {format:?}");
            }
        }
        // Over the edge of the second sheet too, but not by more than 1 %.
        let endless = |h| page(0.0, slide(h)).height(PaperFormat::Endless) / A4_HEIGHT;
        assert_eq!(endless(2.0 * A4_HEIGHT + 14.0), 2.0);
        assert_eq!(endless(2.0 * A4_HEIGHT + 15.0), 3.0);
        // Ink at the lower edge of the slide keeps its paper.
        let low = page(1414.8, imported(595.0, 842.0));
        assert_eq!(
            sheets(PaperFormat::Endless, std::slice::from_ref(&low)).len(),
            2
        );
        assert!(low.height(PaperFormat::A4) > 1415.0);
    }

    /// Ink and slide below the A4 edge were missing from the file.
    #[test]
    fn an_a4_page_is_as_tall_as_its_slide() {
        let legal = page(1550.0, imported(612.0, 1008.0));
        let height = legal.height(PaperFormat::A4);
        assert!((height - 1000.0 * 1008.0 / 612.0).abs() < 0.01, "{height}");
        let s = sheets(PaperFormat::A4, &[page(0.0, None), legal]);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].height, s[1].height), (A4_HEIGHT, height));
        assert_eq!(s[1].rect().h, height);
        // No PDF page is taller than 14,400 pt: a page of more is cut into sheets.
        let s = sheets(PaperFormat::A4, &[page(0.0, slide(30_000.0))]);
        assert_eq!(s.len(), 22);
        assert!(s.iter().all(|s| s.height == A4_HEIGHT));
        for h in [f32::NAN, f32::INFINITY] {
            assert_eq!(page(h, slide(h)).height(PaperFormat::A4), A4_HEIGHT);
        }
    }

    #[test]
    fn paper_marks_follow_the_screen() {
        let grid = marks(
            PaperPattern::Grid,
            PaperFormat::A4,
            A4_HEIGHT,
            0.0,
            A4_HEIGHT,
        );
        // The top edge has no rule; the first is 5 mm down.
        assert!((grid.rows[0].0 - GRID_STEP).abs() < 1e-3);
        assert_eq!(grid.rows.len(), 59);
        assert_eq!(grid.columns.len(), 41);
        let lined = marks(
            PaperPattern::Lined,
            PaperFormat::A4,
            A4_HEIGHT,
            0.0,
            A4_HEIGHT,
        );
        assert!((lined.rows[0].0 - 3.0 * LINE_STEP).abs() < 1e-3);
        assert_eq!(lined.columns, vec![(MARGIN_X, light::RULE_MARGIN)]);
        let endless = marks(
            PaperPattern::Lined,
            PaperFormat::Endless,
            2.0 * A4_HEIGHT,
            A4_HEIGHT,
            2.0 * A4_HEIGHT,
        );
        assert!(endless.rows.iter().all(|(y, _)| *y >= A4_HEIGHT));
        let dots = marks(
            PaperPattern::Dotted,
            PaperFormat::A4,
            A4_HEIGHT,
            0.0,
            A4_HEIGHT,
        );
        assert_eq!(dots.dots.len(), 59 * 41);
        assert!(
            marks(
                PaperPattern::Blank,
                PaperFormat::A4,
                A4_HEIGHT,
                0.0,
                A4_HEIGHT
            ) == Marks::default()
        );
    }

    #[test]
    fn a4_at_200_dpi_is_1654_by_2339() {
        assert_eq!(pixels(PAGE_WIDTH, A4_HEIGHT, 200.0), (1654, 2339));
        assert_eq!(
            slide_width(PageRect {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h: 562.5
            }),
            1654
        );
    }
}
