//! The formula corpus of SP-PDF as a golden test (ADR-0015): at least 99 % of the 656 formulas
//! KaTeX accepts convert, and no output holds Typst code the converter did not write itself.
//! Compiling them with Typst is the golden of the study PDF (`tests/typeset.rs`).
//!
//! Sources and licences of the corpus are in `tests/corpus/LICENSES.txt`.

use paigares_export::conv::convert;
use serde_json::Value;

/// The formulas KaTeX accepts: id, LaTeX, display.
pub fn corpus() -> Vec<(String, String, bool)> {
    let text = include_str!("corpus/formulas.jsonl");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Value>(l).expect("a JSON line"))
        .filter(|v| v["katex_ok"] == Value::Bool(true))
        .map(|v| {
            (
                v["id"].as_str().unwrap().to_owned(),
                v["latex"].as_str().unwrap().to_owned(),
                v["display"].as_bool().unwrap_or(false),
            )
        })
        .collect()
}

/// The code forms the converter writes after a `#`; besides these it writes lengths (`#0.9em`).
/// Anything else after a `#` would be input that reached Typst's code mode.
const OWN_CODE: &[&str] = &[
    "h(",
    "none",
    "true",
    "left",
    "right",
    "text(",
    "pgarray(",
    "pgaligned(",
    "pgboxed(",
    "pgrule(",
    "pghide(",
    "pglap(",
    "box(",
    "strike(",
    "scale(",
    "(",
];

fn is_length(code: &str) -> bool {
    let number = code
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(code.len());
    number > 0
        && ["em", "pt", "%"]
            .iter()
            .any(|u| code[number..].starts_with(u))
}

/// The output without the contents of Typst string literals, which are data, not code.
fn outside_strings(out: &str) -> String {
    let mut kept = String::with_capacity(out.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in out.chars() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        if c == '"' && !kept.ends_with('\\') {
            in_string = true;
        }
        kept.push(c);
    }
    kept
}

fn only_own_code(out: &str) -> bool {
    let out = outside_strings(out);
    out.match_indices('#').all(|(i, _)| {
        let rest = &out[i + 1..];
        // An escaped `\#` is a literal hash sign.
        (i > 0 && out.as_bytes()[i - 1] == b'\\')
            || OWN_CODE.iter().any(|c| rest.starts_with(c))
            || is_length(rest)
    })
}

#[test]
fn at_least_99_percent_of_the_corpus_converts() {
    let corpus = corpus();
    assert_eq!(corpus.len(), 656, "the corpus of SP-PDF");
    let mut failed = Vec::new();
    for (id, latex, display) in &corpus {
        match convert(latex, *display) {
            Ok(out) => assert!(only_own_code(&out), "{id}: {out}"),
            Err(e) => failed.push(format!("{id}: {e}")),
        }
    }
    let ok = corpus.len() - failed.len();
    assert!(
        ok * 100 >= corpus.len() * 99,
        "{ok} of {} convert; failed: {failed:#?}",
        corpus.len()
    );
}

#[test]
fn converting_is_deterministic() {
    for (id, latex, display) in corpus().iter().take(100) {
        assert_eq!(
            convert(latex, *display).ok(),
            convert(latex, *display).ok(),
            "{id}"
        );
    }
}

/// Review of the first build: arguments that are commands recursed past the nesting limit, and
/// a deep enough formula overflowed the stack.
#[test]
fn deep_formulas_are_refused_not_a_crash() {
    let deep = r"\sqrt".repeat(3000) + " x";
    assert!(convert(&deep, true).is_err());
    let hats = r"\hat".repeat(3000) + " x";
    assert!(convert(&hats, false).is_err());
    assert!(convert(r"\def\a{\sqrt\a}\a", true).is_err());
    // Within the limit it still converts.
    assert!(convert(&(r"\sqrt".repeat(20) + " x"), true).is_ok());
}

/// Review of the first build: a line break at the end of a group became a `\` right before the
/// `,` or `)` that closes the argument, which Typst reads as an escape.
#[test]
fn a_line_break_at_the_end_of_a_group_is_dropped() {
    for (src, display) in [
        (r"\frac{a\\}{b}", true),
        (r"\sqrt{a\\}", true),
        (r"\textcolor{red}{a\\}", false),
        (r"\text{a\\}", false),
    ] {
        let out = convert(src, display).unwrap();
        for bad in ["\\,", "\\)", "\\$"] {
            assert!(!out.contains(bad), "{src}: {out}");
        }
    }
}
