//! The LaTeX project (plan, "Export"): `main.tex`, one file per lecture, only the packages in
//! use, unchecked readings as figures of their ink. It compiles with pdfLaTeX and LuaLaTeX where
//! they are installed (the test says so and passes without them).

mod common;

use std::path::Path;
use std::process::Command;

use paigares_export::latex::{project, text};
use paigares_export::study::study_source;
use paigares_export::zip;
use paigares_model::BlockType;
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

/// The project compiles with `engine`; says so and passes where it is not installed.
fn compiles(engine: &str, files: &[(String, Vec<u8>)]) {
    let dir = tempfile::tempdir().unwrap();
    for (name, bytes) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let Some(out) = compile(engine, dir.path()) else {
        eprintln!("{engine} is not installed: skipped");
        return;
    };
    let log = std::fs::read_to_string(dir.path().join("main.log")).unwrap_or_default();
    assert!(
        out.status.success(),
        "{engine} failed:\n{}",
        log.lines().rev().take(40).collect::<Vec<_>>().join("\n")
    );
    assert!(dir.path().join("main.pdf").exists());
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
    // A slide that came as a JPEG.
    bundle.slides.insert(
        (paigares_model::Hash::of(b"%PDF"), 3),
        include_bytes!("fixtures/slides/canvas.jpg").to_vec(),
    );
    let p = project(&bundle);
    for engine in ["pdflatex", "lualatex"] {
        if let Ok(keep) = std::env::var("PAIGARES_KEEP_TEX") {
            for (name, bytes) in &p.files {
                let path = std::path::Path::new(&keep).join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, bytes).unwrap();
            }
        }
        compiles(engine, &p.files);
    }
}

/// Regression (issue 128): corrections typed with Unicode maths signs, in a formula of its own
/// and inside a line of text, compile with both engines.
#[test]
fn formulas_typed_with_unicode_signs_compile() {
    let mut bundle = common::bundle();
    common::confirm_math(&mut bundle, "Y = ¬(A ∧ B) ∨ (x₁₀ ≤ y²) → ℝ");
    common::confirm_math(&mut bundle, "∀n ≥ n₀: f(n) ∈ O(n²), δ: Q × Σ → Q, α ≠ β");
    // A Greek letter inside `\text{...}` stopped pdfLaTeX as well.
    common::confirm_math(
        &mut bundle,
        r"f(x) = \begin{cases} 1 & \text{für α ≤ x₁, κ > 0} \\ 0 & \mbox{falls $β ≠ 0$} \end{cases}",
    );
    common::confirm_inline_math(&mut bundle, "Es gilt ", "w ∈ Σ* ∖ L, (255)₁₀ = (FF)₁₆", ".");
    let p = project(&bundle);
    let lecture = file(&p.files, "vorlesung-08.tex");
    assert!(
        lecture.contains(r"Y = \neg(A \land B) \lor (x_{10} \leq y^{2}) \rightarrow \mathbb{R}"),
        "{lecture}"
    );
    assert!(lecture.contains(r"\(w \in \Sigma* \setminus L, (255)_{10} = (FF)_{16}\)"));
    // Said here as well, because not every machine that runs this has TeX.
    assert!(
        lecture.contains(r"\text{für $\alpha$ $\leq$ x$_{1}$, $\kappa$ > 0}")
            && lecture.contains(r"\mbox{falls $\beta \neq 0$}"),
        "{lecture}"
    );
    assert!(p.as_ink.is_empty(), "{:?}", p.as_ink);
    for engine in ["pdflatex", "lualatex"] {
        compiles(engine, &p.files);
    }
}

/// The project of a lecture with nothing but this text: the course's title and the text of one
/// block.
fn only_text(title: &str, block: BlockType, text: &str) -> Vec<(String, Vec<u8>)> {
    let mut bundle = common::bundle();
    let doc = bundle.doc.as_mut().unwrap();
    doc.course.title = title.into();
    doc.blocks.clear();
    common::confirm_text(&mut bundle, text);
    bundle.doc.as_mut().unwrap().blocks[0].block_type = block;
    project(&bundle).files
}

/// Every symbol text sets as maths, whatever its table holds.
fn symbols() -> Vec<char> {
    ('\u{80}'..=char::MAX)
        .filter(|c| text(&c.to_string()).starts_with(r"\("))
        .collect()
}

/// `text` turns ℝ into `\mathbb{R}`, which amssymb defines, but only formulas loaded it: a lecture
/// with the symbol in its text or title alone did not compile. Needs no TeX.
#[test]
fn a_symbol_in_text_loads_the_package_it_needs() {
    const LOADS: &str = r"\usepackage{amsmath,amssymb}";
    let places = [
        BlockType::Paragraph,
        BlockType::Heading,
        BlockType::List,
        BlockType::Definition,
        BlockType::Proof,
    ];
    let all = symbols();
    assert!(all.len() > 70 && all.contains(&'ℝ') && all.contains(&'≤'));
    for c in all {
        let needed = text(&c.to_string()).contains(r"\mathbb");
        let s = format!("Sei x {c} y");
        for block in places {
            let files = only_text("Analysis", block, &s);
            let main = file(&files, "main.tex");
            assert_eq!(main.contains(LOADS), needed, "{c} in {block:?}");
        }
        let files = only_text(&s, BlockType::Paragraph, "Text");
        let main = file(&files, "main.tex");
        assert_eq!(main.contains(LOADS), needed, "{c} in the title");
        assert!(main.contains(&format!(r"\title{{Sei x {} y}}", text(&c.to_string()))));
    }
    // Only the packages in use: text without a symbol loads none of them, and neither does code,
    // where a listing shows a question mark.
    for (block, s) in [(BlockType::Paragraph, "Text"), (BlockType::Code, "x ∈ ℝ")] {
        let files = only_text("Analysis", block, s);
        assert!(!file(&files, "main.tex").contains(LOADS), "{s}");
    }
}

/// Every symbol of the table compiles from text alone, with what the project loads for it: first
/// those that load no package, then all.
#[test]
fn text_with_every_symbol_compiles() {
    let all: String = symbols().iter().map(|c| format!("{c} ")).collect();
    let plain: String = symbols()
        .iter()
        .filter(|c| !text(&c.to_string()).contains(r"\mathbb"))
        .map(|c| format!("{c} "))
        .collect();
    for s in [plain, all] {
        for block in [BlockType::Heading, BlockType::List, BlockType::Theorem] {
            let files = only_text(&s, block, &s);
            for engine in ["pdflatex", "lualatex"] {
                compiles(engine, &files);
            }
        }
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

/// Regression (24 December 2026): "2   f(x) = x²" was set as twice f(x), and lines of code ran
/// together in one paragraph.
#[test]
fn a_numbered_sheet_keeps_its_numbers_beside_its_formulas() {
    let mut bundle = common::bundle();
    common::numbered(&mut bundle);
    let p = project(&bundle);
    assert_eq!(p.as_ink, project(&common::bundle()).as_ink);
    let lecture = file(&p.files, "vorlesung-08.tex");
    let sheet = &lecture[lecture.find(r"\begin{enumerate}").expect("a list")..];
    assert_eq!(
        sheet,
        r"\begin{enumerate}
\item[1]
Ein Baum hat eine Wurzel.

\item[2]
\(\displaystyle f(x) = x^2\)

\item[3]
\leavevmode
\begin{lstlisting}[aboveskip=-0.75\baselineskip]
for (int i = 0; i < 3; i++) {
    print(i);
}
\end{lstlisting}

\item[4]
\(\displaystyle
\begin{aligned}[t]
5y - 4 &= 21 \\
5y &= 25
\end{aligned}
\)

\item[5]
\texttt{return a;}

\end{enumerate}

Danach geht es ohne Nummer weiter.

"
    );
    for engine in ["pdflatex", "lualatex"] {
        compiles(engine, &p.files);
    }

    let source = study_source(&bundle, &Default::default());
    for line in [
        "#pgline(\"1\")[#\"Ein Baum hat eine Wurzel.\"]",
        "#pgline(\"2\")[$",
        "#pgitem(\"3\")[#raw(\"for (int i = 0; i < 3; i++) {\\n    print(i);\\n}\", block: true)]",
        "#pgitem(\"4\")[$",
        "#pgline(\"5\")[#raw(\"return a;\", block: false)]",
        "\n\n#\"Danach geht es ohne Nummer weiter.\"",
    ] {
        assert!(source.main.contains(line), "{line}\n{}", source.main);
    }
    // Every block still has its place in the source, for Typst's errors.
    assert_eq!(source.blocks.len(), bundle.doc.unwrap().blocks.len());
}
