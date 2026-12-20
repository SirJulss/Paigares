//! Fuzz target for what a note can put into an export: the LaTeX text escaper, the formula gate
//! of the LaTeX project, the Typst string literal and the formula converter.
//!
//! None of them may panic, and nothing from the input may become a command: escaped LaTeX text
//! keeps every special character behind a backslash and its braces balanced, a formula the gate
//! lets through holds no character code, comment or file command, a Typst string literal ends
//! only at its last quote, and a converted formula holds no Typst code the converter did not
//! write itself.
#![no_main]

use libfuzzer_sys::fuzz_target;
use paigares_export::{conv, latex, study};

/// The code the converter writes after a `#`, besides lengths like `#0.9em`.
const OWN_CODE: &[&str] = &[
    "h(", "none", "true", "left", "right", "text(", "pgarray(", "pgaligned(", "pgboxed(",
    "pgrule(", "pghide(", "pglap(", "box(", "strike(", "scale(", "(",
];

fn outside_strings(out: &str) -> String {
    let mut kept = String::new();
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

fn is_length(code: &str) -> bool {
    let n = code
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(code.len());
    n > 0 && ["em", "pt", "%"].iter().any(|u| code[n..].starts_with(u))
}

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    // LaTeX text: every special character escaped, braces balanced, no control characters.
    let text = latex::text(input);
    assert!(!text.chars().any(char::is_control));
    let bytes = text.as_bytes();
    let mut depth: i64 = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let escaped = i > 0 && bytes[i - 1] == b'\\';
        match b {
            b'%' | b'#' | b'&' | b'_' | b'$' if !escaped => panic!("{b} unescaped in {text:?}"),
            b'{' if !escaped => depth += 1,
            b'}' if !escaped => depth -= 1,
            _ => {}
        }
        assert!(depth >= 0, "{text:?}");
    }
    assert_eq!(depth, 0, "{text:?}");

    // The formula gate: what it lets through reads no file, defines nothing, has no comment.
    if latex::math_safe(input) {
        assert!(!input.contains("^^"));
        let b = input.as_bytes();
        let mut i = 0;
        let mut escaped = false;
        while i < b.len() {
            if b[i] == b'%' {
                assert!(escaped, "a comment in {input:?}");
            }
            if b[i] == b'\\' && !escaped {
                let end = b[i + 1..]
                    .iter()
                    .position(|c| !c.is_ascii_alphabetic())
                    .map_or(b.len(), |n| i + 1 + n);
                let word = &input[i + 1..end];
                assert!(
                    ![
                        "input", "write", "def", "catcode", "csname", "openout", "openin",
                        "immediate", "include", "read", "special", "directlua", "let",
                        "newcommand", "renewcommand",
                    ]
                    .contains(&word),
                    "{word} in {input:?}"
                );
            }
            escaped = b[i] == b'\\' && !escaped;
            i += 1;
        }
    }

    // A Typst string literal ends at its last character only.
    let s = study::typst_str(input);
    assert!(s.starts_with('"') && s.ends_with('"') && !s.contains('\n'));
    let inner = &s[1..s.len() - 1];
    let mut escaped = false;
    for c in inner.chars() {
        assert!(escaped || c != '"', "{s:?}");
        escaped = c == '\\' && !escaped;
    }
    assert!(!escaped, "{s:?}");

    // Converted formulas hold only the converter's own code.
    for display in [false, true] {
        if let Ok(out) = conv::convert(input, display) {
            let out = outside_strings(&out);
            for (i, _) in out.match_indices('#') {
                let rest = &out[i + 1..];
                let own = (i > 0 && out.as_bytes()[i - 1] == b'\\')
                    || OWN_CODE.iter().any(|c| rest.starts_with(c))
                    || is_length(rest);
                assert!(own, "{out:?}");
            }
        }
    }
});
