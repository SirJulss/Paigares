//! The LaTeX project (plan, "Export"): `main.tex`, one file per lecture, only the packages in
//! use, unchecked readings as figures of their ink. It compiles with pdfLaTeX and LuaLaTeX where
//! they are installed (the test says so and passes without them).

mod common;

use std::path::Path;
use std::process::Command;

use paigares_export::latex::project;
use paigares_export::zip;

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
