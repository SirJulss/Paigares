//! What an export of one section needs, gathered by the core under its lock and handed to a
//! worker: the typeset document of the chosen pages, the strokes of its blocks, the slide images
//! and the words of the labels. The writers read nothing else.

use std::collections::BTreeMap;

use paigares_model::ast::{Block, Content, Doc};
use paigares_model::export::SlideWanted;
use paigares_model::ops::Paper;
use paigares_model::{DocId, Hash, SectionKind, StrokeId};

use crate::ink::InkLine;
use crate::sheet::{self, InkPage};

/// The language of the words an export writes itself (headings, environment names, dates).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Words {
    /// German.
    #[default]
    De,
    /// English.
    En,
}

impl Words {
    /// The name of a section kind: "Vorlesung", "Lecture".
    pub const fn section(self, kind: SectionKind) -> &'static str {
        match (self, kind) {
            (Words::De, SectionKind::Lecture) => "Vorlesung",
            (Words::De, SectionKind::Tutorial) => "Übung",
            (Words::De, SectionKind::Sheet) => "Blatt",
            (Words::De, SectionKind::Exam) => "Klausur",
            (Words::En, SectionKind::Lecture) => "Lecture",
            (Words::En, SectionKind::Tutorial) => "Tutorial",
            (Words::En, SectionKind::Sheet) => "Sheet",
            (Words::En, SectionKind::Exam) => "Exam",
        }
    }

    /// The file name stem of a section kind: `vorlesung`, `lecture`.
    pub const fn section_file(self, kind: SectionKind) -> &'static str {
        match (self, kind) {
            (Words::De, SectionKind::Lecture) => "vorlesung",
            (Words::De, SectionKind::Tutorial) => "uebung",
            (Words::De, SectionKind::Sheet) => "blatt",
            (Words::De, SectionKind::Exam) => "klausur",
            (Words::En, SectionKind::Lecture) => "lecture",
            (Words::En, SectionKind::Tutorial) => "tutorial",
            (Words::En, SectionKind::Sheet) => "sheet",
            (Words::En, SectionKind::Exam) => "exam",
        }
    }

    /// "Folie", "Slide".
    pub const fn slide(self) -> &'static str {
        match self {
            Words::De => "Folie",
            Words::En => "Slide",
        }
    }

    /// "Seite", "Page".
    pub const fn page(self) -> &'static str {
        match self {
            Words::De => "Seite",
            Words::En => "Page",
        }
    }

    /// A date written out: "20. Dezember 2026", "20 December 2026" (UTC).
    pub fn date(self, ms: u64) -> String {
        let (y, m, d) = civil_from_days((ms / 86_400_000) as i64);
        const DE: [&str; 12] = [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ];
        const EN: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let i = (m - 1) as usize;
        match self {
            Words::De => format!("{d}. {} {y}", DE[i]),
            Words::En => format!("{d} {} {y}", EN[i]),
        }
    }
}

/// Year, month and day of a day count since 1 January 1970 (H. Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Everything an export of one section draws from.
#[derive(Clone, Debug, Default)]
pub struct Bundle {
    /// The document of the chosen pages.
    pub doc: Option<Doc>,
    /// The strokes of the blocks, by page and stroke.
    pub ink: BTreeMap<(DocId, StrokeId), InkLine>,
    /// Slides as PNG or JPEG at 200 dpi, by PDF and page (plan, 20.12.2026: slides export as images).
    pub slides: BTreeMap<(Hash, u32), Vec<u8>>,
    /// The words of the labels.
    pub words: Words,
    /// The course's paper: the handwriting exports draw it.
    pub paper: Paper,
    /// The chosen pages with all their ink, for the handwriting PDF and the images; empty for
    /// the typeset formats.
    pub pages: Vec<InkPage>,
    /// The document title of a PDF ("Theoretische Informatik, Vorlesung 8").
    pub title: Option<String>,
}

impl Bundle {
    /// The slides this export draws, each once, in the order they appear: the slides of the
    /// typeset document's blocks and the backgrounds of the pages. Each is asked for as wide as
    /// it is drawn at 200 dpi, the widest place it appears.
    pub fn slides_wanted(&self) -> Vec<SlideWanted> {
        let blocks = self
            .doc
            .iter()
            .flat_map(|d| &d.blocks)
            .filter_map(|b| match &b.content {
                Content::Slide { background } => Some(*background),
                _ => None,
            });
        let pages = self.pages.iter().filter_map(|p| p.background);
        let mut out: Vec<SlideWanted> = Vec::new();
        for bg in blocks.chain(pages) {
            let r = bg.rect;
            if !(r.w.is_finite() && r.h.is_finite() && r.w > 0.0 && r.h > 0.0) {
                continue;
            }
            let width = sheet::slide_width(r);
            let height =
                ((f64::from(width) * f64::from(r.h) / f64::from(r.w)).round() as u32).max(1);
            match out
                .iter_mut()
                .find(|w| (w.blob, w.page) == (bg.blob, bg.page))
            {
                Some(w) if w.width >= width => {}
                Some(w) => {
                    w.width = width;
                    w.height = height;
                }
                None => out.push(SlideWanted {
                    blob: bg.blob,
                    page: bg.page,
                    width,
                    height,
                }),
            }
        }
        out
    }

    /// The strokes of a block that are there.
    pub fn lines<'a>(&'a self, block: &Block) -> Vec<&'a InkLine> {
        block
            .strokes
            .iter()
            .filter_map(|s| self.ink.get(&(block.page, *s)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_written_out() {
        assert_eq!(Words::De.date(1_797_400_000_000), "16. Dezember 2026");
        assert_eq!(Words::En.date(0), "1 January 1970");
        assert_eq!(Words::De.date(951_782_400_000), "29. Februar 2000");
    }
}
