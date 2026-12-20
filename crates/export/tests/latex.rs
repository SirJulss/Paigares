//! The LaTeX project (plan, "Export"): `main.tex`, one file per lecture, only the packages in
//! use, unchecked readings as figures of their ink. It compiles with pdfLaTeX and LuaLaTeX where
//! they are installed (the test says so and passes without them).

mod common;

use std::path::Path;
use std::process::Command;

use paigares_export::latex::project;
use paigares_export::study::study_source;
use paigares_export::zip;
use paigares_model::ast::BlockStatus;

fn file<'a>(files: &'a [(String, Vec<u8>)], name: &str) -> &'a str {
    let (_, bytes) = files.iter().find(|(n, _)| n == name).unwrap_or_else(|| {
        panic!(
            "{name} in {:?}",
            files.iter().map(|f| &f.0).collect::<Vec<_>>()
        )
    });
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn a_lecture_becomes_a_project() {
    let p = project(&common::bundle());
    assert_eq!(p.files[0].0, "main.tex");
    let main = file(&p.files, "main.tex");
    let lecture = file(&p.files, "vorlesung-08.tex");
    assert!(main.contains(r"\input{vorlesung-08}"));
    assert!(main.contains(r"\usepackage{amsmath,amssymb}"));
    assert!(main.contains(r"\usepackage{listings}"));
    assert!(main.contains(r"\newtheorem{theorem}{Satz}"));
    assert!(!main.contains("fontspec") && !main.contains("minted"));
    assert!(!main.contains("tikz"), "only the packages in use");
    assert!(main.contains(r"\title{Analysis \& Lineare Algebra}"));
    assert!(lecture.contains(r"\section*{Vorlesung 8}"));
    assert!(lecture.contains(r"\(\varepsilon > 0\)"));
    assert!(lecture.contains(r"5 \$ \& 50 \%"));
    assert!(
        lecture.contains(r"\end {lstlisting}"),
        "code cannot end its listing"
    );
    assert!(
        !lecture.contains(common::UNCERTAIN),
        "unchecked readings are ink"
    );
    assert!(
        p.files
            .iter()
            .any(|(n, _)| n.starts_with("figures/ink-") && n.ends_with(".pdf"))
    );
    assert!(p.as_ink.is_empty());
    let archive = zip::stored(&p.files).unwrap();
    assert_eq!(&archive[..2], b"PK");
}

fn compile(engine: &str, dir: &Path) -> Option<std::process::Output> {
    Command::new(engine)
        .args([
            "-no-shell-escape",
            "-interaction=nonstopmode",
            "-halt-on-error",
            "main.tex",
        ])
        .current_dir(dir)
        .output()
        .ok()
}

#[test]
fn the_project_compiles_with_pdflatex_and_lualatex() {
    let mut bundle = common::bundle();
    common::confirm_math(
        &mut bundle,
        r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix} \cdot \mathbb{R}^2",
    );
    common::confirm_math(&mut bundle, r"\begin{align*} a &= b \\ &= c \end{align*}");
    // Review of the first build: commands KaTeX knows and plain LaTeX does not.
    for tex in [
        r"a \coloneqq \bm{x}",
        r"\braket{\psi} + \llbracket a \rrbracket",
        r"\argmax_x f(x) \in \R, \lang x \rang",
    ] {
        common::confirm_math(&mut bundle, tex);
    }
    common::confirm_text(&mut bundle, r#"Er sagte "ok" und "so"."#);
    // An environment of its own inside running text goes in as ink.
    common::confirm_inline_math(
        &mut bundle,
        "Es gilt ",
        r"\begin{align}x&=1\end{align}",
        ".",
    );
    let p = project(&bundle);
    for engine in ["pdflatex", "lualatex"] {
        let dir = tempfile::tempdir().unwrap();
        for (name, bytes) in &p.files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        if let Ok(keep) = std::env::var("PAIGARES_KEEP_TEX") {
            for (name, bytes) in &p.files {
                let path = std::path::Path::new(&keep).join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, bytes).unwrap();
            }
        }
        let Some(out) = compile(engine, dir.path()) else {
            eprintln!("{engine} is not installed: skipped");
            continue;
        };
        let log = std::fs::read_to_string(dir.path().join("main.log")).unwrap_or_default();
        assert!(
            out.status.success(),
            "{engine} failed:\n{}",
            log.lines().rev().take(40).collect::<Vec<_>>().join("\n")
        );
        assert!(dir.path().join("main.pdf").exists());
    }
}

/// Issue 74: handwritten lines of one paragraph are set as one paragraph in both writers, and a
/// line that is not typeset keeps its place.
#[test]
fn lines_of_one_paragraph_flow_together() {
    let mut bundle = common::bundle();
    common::add_line(
        &mut bundle,
        "Erste Zeile des Absatzes",
        BlockStatus::Read,
        false,
    );
    common::add_line(&mut bundle, "und seine zweite.", BlockStatus::Read, true);
    common::add_line(&mut bundle, "Ein neuer Absatz", BlockStatus::Read, false);
    common::add_line(&mut bundle, "noch zu pruefen", BlockStatus::Uncertain, true);
    common::add_line(&mut bundle, "nach der Tinte.", BlockStatus::Read, true);

    let p = project(&bundle);
    let lecture = file(&p.files, "vorlesung-08.tex");
    assert!(
        lecture.contains("Erste Zeile des Absatzes\nund seine zweite.\n\nEin neuer Absatz\n\n"),
        "{lecture}"
    );
    // The unchecked line is a figure of its ink between two paragraphs.
    assert!(!lecture.contains("noch zu pruefen"));
    assert!(lecture.contains("\n\nnach der Tinte.\n"));

    let source = study_source(&bundle, &Default::default());
    assert!(
        source.main.contains(
            "#\"Erste Zeile des Absatzes\"\n#\"und seine zweite.\"\n\n#\"Ein neuer Absatz\"\n\n"
        ),
        "{}",
        source.main
    );
    assert!(source.main.contains("\n\n#\"nach der Tinte.\""));
    // Every block still has its own place in the source, for Typst's errors.
    let n = bundle.doc.as_ref().unwrap().blocks.len();
    assert_eq!(source.blocks.len(), n);
    for pair in source.blocks.windows(2) {
        assert!(pair[0].0.end <= pair[1].0.start);
    }
    let (range, _) = &source.blocks[n - 4];
    assert_eq!(&source.main[range.clone()], "#\"und seine zweite.\"");
}
