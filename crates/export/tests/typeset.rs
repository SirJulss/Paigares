//! The study PDF through Typst (ADR-0015): the formula corpus converts and compiles (at least
//! 99 %), a document with every kind of block becomes a PDF, a formula Typst rejects turns its
//! block into ink instead of failing the export, and the deadline holds.
#![cfg(feature = "pdf")]

mod common;

use std::collections::BTreeSet;

use paigares_export::latex::project;
use paigares_export::study::{study_pdf, study_source};
use paigares_export::typst_engine::{TypstEngine, font_families};
use paigares_export::{PdfOptions, TypesetDoc, TypesetError, Typesetter, conv};
use paigares_model::CancelToken;
use paigares_model::ast::Content;

#[test]
fn the_fonts_are_there() {
    let families = font_families();
    for f in [
        "Libertinus Serif",
        "New Computer Modern Math",
        "Atkinson Hyperlegible Mono",
    ] {
        assert!(families.iter().any(|x| x == f), "{f} in {families:?}");
    }
}

/// Compiles the formulas as one document; a formula Typst rejects is taken out and the rest
/// compiled again, so one run finds every failure.
#[test]
fn at_least_99_percent_of_the_corpus_converts_and_compiles() {
    let corpus = common::corpus();
    let mut ok: Vec<(String, String)> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for (id, latex, display) in &corpus {
        match conv::convert(latex, *display) {
            Ok(code) if *display => ok.push((id.clone(), format!("$ {code} $"))),
            Ok(code) => ok.push((id.clone(), format!("${}$", code.trim()))),
            Err(e) => failed.push(format!("{id}: convert: {e}")),
        }
    }
    let engine = TypstEngine::default();
    loop {
        let mut source = format!(
            "#set text(font: \"Libertinus Serif\")\n#show math.equation: set text(font: \"New Computer Modern Math\")\n{}\n",
            conv::PRELUDE
        );
        let mut spans = Vec::new();
        for (id, code) in &ok {
            let start = source.len();
            source.push_str(code);
            spans.push((start..source.len(), id.clone()));
            source.push_str("\n\n");
        }
        let doc = TypesetDoc {
            source,
            files: Vec::new(),
        };
        match engine.render(&doc, &PdfOptions::default(), CancelToken::new()) {
            Ok(pdf) => {
                assert!(pdf.starts_with(b"%PDF"));
                break;
            }
            Err(TypesetError::Rejected(message, at)) => {
                let bad: BTreeSet<String> = spans
                    .iter()
                    .filter(|(r, _)| {
                        at.iter()
                            .any(|a| a.start < r.end && r.start < a.end.max(a.start + 1))
                    })
                    .map(|(_, id)| id.clone())
                    .collect();
                assert!(!bad.is_empty(), "an error outside every formula: {message}");
                for id in &bad {
                    failed.push(format!("{id}: typst: {message}"));
                }
                ok.retain(|(id, _)| !bad.contains(id));
            }
            Err(e) => panic!("{e}"),
        }
    }
    let good = corpus.len() - failed.len();
    assert!(
        good * 100 >= corpus.len() * 99,
        "{good} of {} convert and compile; failed: {failed:#?}",
        corpus.len()
    );
}

#[test]
fn a_lecture_becomes_a_study_pdf() {
    let bundle = common::bundle();
    let source = study_source(&bundle, &BTreeSet::new());
    assert!(source.main.contains("#heading(level: 1)"));
    assert!(source.files.iter().any(|(p, _)| p.starts_with("ink/")));
    assert!(
        !source.main.contains(common::UNCERTAIN),
        "an uncertain reading goes in as ink"
    );
    assert!(source.main.contains("Satz 1."));
    let out = study_pdf(&bundle, &TypstEngine::default(), &CancelToken::new()).unwrap();
    assert!(out.pdf.starts_with(b"%PDF"));
    assert!(out.pdf.len() > 1000);
    assert!(out.as_ink.is_empty(), "{:?}", out.as_ink);
}

#[test]
fn a_numbered_sheet_compiles_and_a_rejected_part_becomes_ink() {
    let mut bundle = common::bundle();
    common::numbered(&mut bundle);
    let out = study_pdf(&bundle, &TypstEngine::default(), &CancelToken::new()).unwrap();
    assert!(out.as_ink.is_empty(), "{:?}", out.as_ink);
    // One step of a calculation as ink: the others stay typeset, and the number stays.
    let n = bundle.doc.as_ref().unwrap().blocks.len();
    let source = study_source(&bundle, &BTreeSet::from([n - 3]));
    assert!(source.main.contains("#pgline(\"4\")[$"), "{}", source.main);
    assert!(!source.main.contains("5y = 25"));
}

#[test]
fn a_formula_typst_rejects_becomes_ink() {
    let mut bundle = common::bundle();
    // A formula the converter takes but Typst cannot lay out: a confirmed block.
    common::confirm_math(&mut bundle, r"\rule{1em}{-5em}");
    let out = study_pdf(&bundle, &TypstEngine::default(), &CancelToken::new());
    // Either Typst takes it or the block goes in as ink; the export never fails for it.
    assert!(out.unwrap().pdf.starts_with(b"%PDF"));
}

#[test]
fn text_from_notes_never_reaches_typst_code() {
    let mut bundle = common::bundle();
    common::confirm_text(&mut bundle, r##"#read("/etc/passwd") ]) #let x = 1 $ \"##);
    let source = study_source(&bundle, &BTreeSet::new());
    assert!(source.main.contains(r##"#"#read(\"/etc/passwd\")"##));
    let out = study_pdf(&bundle, &TypstEngine::default(), &CancelToken::new()).unwrap();
    assert!(out.pdf.starts_with(b"%PDF"));
}

/// Review of the first build: a block that went in as ink but had no strokes vanished.
#[test]
fn a_block_without_ink_keeps_its_text() {
    let mut bundle = common::bundle();
    common::confirm_inline_math(&mut bundle, "Kaputt ", r"\frac{1}{", " hier");
    let source = study_source(&bundle, &BTreeSet::new());
    assert!(
        source
            .main
            .contains(r#"#raw("Kaputt $\\frac{1}{$ hier", block: true)"#),
        "{}",
        source.main
    );
}

/// Typst cuts off what is taller than the page, and TeX lets it run off the paper: a US Legal
/// slide at the text width lost its lower edge. Both writers shrink it.
#[test]
fn a_tall_slide_fits_on_the_page_of_both_writers() {
    let mut bundle = common::bundle();
    let ratio = 1008.0 / 612.0;
    let blocks = &mut bundle.doc.as_mut().unwrap().blocks;
    let mut slides = 0;
    for b in blocks.iter_mut() {
        if let Content::Slide { background } = &mut b.content {
            background.rect.w = 1000.0;
            background.rect.h = 1000.0 * ratio;
            bundle
                .slides
                .insert((background.blob, background.page), b"png".to_vec());
            slides += 1;
        }
    }
    assert!(slides > 0);
    // The width written after `before`, in the unit `unit`.
    let width = |text: &str, before: &str, after: &str, unit: &str| -> f32 {
        let at = text.find(before).unwrap_or_else(|| panic!("{before}"));
        let rest = &text[at + before.len()..];
        let rest = &rest[rest.find(after).unwrap() + after.len()..];
        rest[..rest.find(unit).unwrap()].parse().unwrap()
    };
    let main = study_source(&bundle, &BTreeSet::new()).main;
    let w = width(&main, "#image(\"slides/", "width: ", "mm)");
    assert!(w * ratio <= 253.0 && w > 150.0, "study: {w} mm wide");
    let files = project(&bundle).files;
    let line = files
        .iter()
        .filter(|(name, _)| name.ends_with(".tex"))
        .flat_map(|(_, bytes)| std::str::from_utf8(bytes).unwrap().lines())
        .find(|l| l.contains("{figures/folie-"))
        .expect("the slide's line");
    let w = width(line, "\\includegraphics", "[width=", "cm]");
    assert!(w * ratio <= 24.7 && w > 14.0, "LaTeX: {w} cm wide");
}

/// Typst keeps the raster images it loads decoded until the PDF is written: 100 slides of an A4
/// script took gigabytes. So it gets each picture inside an SVG, which it hands on as it is.
#[test]
fn a_slide_goes_in_through_an_svg_so_typst_never_holds_it_decoded() {
    let mut bundle = common::bundle();
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 1654, 930);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let rgb: Vec<u8> = (0..1654 * 930).flat_map(|_| [20u8, 40, 200]).collect();
        let mut w = e.write_header().unwrap();
        w.write_image_data(&rgb).unwrap();
    }
    let key = (paigares_model::Hash::of(b"%PDF"), 3);
    bundle.slides.insert(key, png);
    let source = study_source(&bundle, &BTreeSet::new());
    let images: Vec<&str> = source.main.split("#image(\"").skip(1).collect();
    assert!(images.iter().any(|i| i.starts_with("slides/")), "the slide");
    for i in images {
        let file = i.split('"').next().unwrap();
        assert!(file.ends_with(".svg"), "Typst would decode {file}");
    }
    // The picture arrives in the PDF whole.
    let out = study_pdf(&bundle, &TypstEngine::default(), &CancelToken::new()).unwrap();
    let has = |needle: &[u8]| out.pdf.windows(needle.len()).any(|w| w == needle);
    assert!(has(b"/Subtype/Image") || has(b"/Subtype /Image"));
    assert!(has(b"/Width 1654") && has(b"/Height 930"));
}

/// A slide that came as a JPEG stays one: the study PDF and the LaTeX project get its bytes as
/// they are, in a file whose name says what it is.
#[test]
fn a_slide_that_comes_as_a_jpeg_stays_one_in_both_writers() {
    let jpeg = include_bytes!("fixtures/slides/canvas.jpg").to_vec();
    let mut bundle = common::bundle();
    let key = (paigares_model::Hash::of(b"%PDF"), 3);
    bundle.slides.insert(key, jpeg.clone());
    let source = study_source(&bundle, &BTreeSet::new());
    assert!(
        source
            .files
            .iter()
            .any(|(name, bytes)| name.ends_with(".jpg") && *bytes == jpeg),
        "the picture beside the SVG"
    );
    let out = study_pdf(&bundle, &TypstEngine::default(), &CancelToken::new()).unwrap();
    assert!(
        out.pdf.windows(jpeg.len()).any(|w| w == jpeg),
        "the JPEG's bytes in the PDF"
    );
    let files = project(&bundle).files;
    let (name, _) = files
        .iter()
        .find(|(_, bytes)| *bytes == jpeg)
        .expect("the picture in the project");
    assert!(
        name.starts_with("figures/folie-") && name.ends_with(".jpg"),
        "{name}"
    );
    let shown = format!("{{{name}}}");
    assert!(
        files
            .iter()
            .filter(|(n, _)| n.ends_with(".tex"))
            .any(|(_, tex)| std::str::from_utf8(tex).unwrap().contains(&shown)),
        "{shown}"
    );
}
