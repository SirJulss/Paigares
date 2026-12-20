//! The study PDF through Typst (ADR-0015): the formula corpus converts and compiles (at least
//! 99 %), a document with every kind of block becomes a PDF, a formula Typst rejects turns its
//! block into ink instead of failing the export, and the deadline holds.
#![cfg(feature = "pdf")]

mod common;

use std::collections::BTreeSet;
use std::time::Duration;

use paigares_export::study::{study_pdf, study_source};
use paigares_export::typst_engine::{TypstEngine, font_families};
use paigares_export::{PdfOptions, TypesetDoc, TypesetError, Typesetter, conv};
use paigares_model::CancelToken;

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

#[test]
fn the_deadline_and_a_cancel_end_typesetting() {
    // A document that loops for a long time.
    let doc = TypesetDoc {
        source: "#for i in range(100000) { for j in range(100000) { } }".into(),
        files: Vec::new(),
    };
    let engine = TypstEngine {
        deadline: Duration::from_millis(300),
    };
    let started = std::time::Instant::now();
    assert_eq!(
        engine.render(&doc, &PdfOptions::default(), CancelToken::new()),
        Err(TypesetError::Timeout)
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    let cancel = CancelToken::new();
    cancel.cancel();
    assert_eq!(
        TypstEngine::default().render(&doc, &PdfOptions::default(), cancel),
        Err(TypesetError::Cancelled)
    );
}
