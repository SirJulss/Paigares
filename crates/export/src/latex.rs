//! LaTeX helpers. Everything Paigares writes into a `.tex` file passes through an escaper first:
//! text from readings, typed boxes, titles and names must never become a command (`\write18`,
//! `\input`, catcode tricks), and braces must stay balanced.

/// Escapes text for LaTeX text mode. Every special character becomes a command or an escaped
/// character; control characters (including newlines) become spaces, so the result is always a
/// single paragraph that compiles with pdfLaTeX and LuaLaTeX.
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    for c in text.chars() {
        match c {
            '\\' => out.push_str(r"\textbackslash{}"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            '$' => out.push_str(r"\$"),
            '&' => out.push_str(r"\&"),
            '#' => out.push_str(r"\#"),
            '%' => out.push_str(r"\%"),
            '_' => out.push_str(r"\_"),
            '^' => out.push_str(r"\textasciicircum{}"),
            '~' => out.push_str(r"\textasciitilde{}"),
            '<' => out.push_str(r"\textless{}"),
            '>' => out.push_str(r"\textgreater{}"),
            '|' => out.push_str(r"\textbar{}"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The escape sequences `escape_text` produces, longest first.
    const SEQUENCES: &[&str] = &[
        r"\textasciicircum{}",
        r"\textasciitilde{}",
        r"\textbackslash{}",
        r"\textgreater{}",
        r"\textless{}",
        r"\textbar{}",
        r"\{",
        r"\}",
        r"\$",
        r"\&",
        r"\#",
        r"\%",
        r"\_",
    ];

    /// Removes the known escape sequences; what remains must contain no special character.
    fn strip_escapes(s: &str) -> String {
        let mut rest = s;
        let mut plain = String::new();
        'outer: while let Some(c) = rest.chars().next() {
            if c == '\\' {
                for seq in SEQUENCES {
                    if let Some(after) = rest.strip_prefix(seq) {
                        rest = after;
                        continue 'outer;
                    }
                }
            }
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
        plain
    }

    #[test]
    fn known_attacks_stay_text() {
        assert_eq!(
            escape_text(r"\write18{rm -rf ~}"),
            r"\textbackslash{}write18\{rm -rf \textasciitilde{}\}"
        );
        assert_eq!(
            escape_text("50 % & $x_1^2$"),
            r"50 \% \& \$x\_1\textasciicircum{}2\$"
        );
        assert_eq!(escape_text("a\nb\tc"), "a b c");
        assert_eq!(escape_text("Übung ä ß"), "Übung ä ß");
    }

    proptest! {
        #[test]
        fn nothing_special_survives(text in "\\PC*|[\\\\{}$&#%_^~<>|a-z\\n]*") {
            let out = escape_text(&text);
            let plain = strip_escapes(&out);
            prop_assert!(
                !plain.contains(['\\', '{', '}', '$', '&', '#', '%', '_', '^', '~']),
                "{out:?}"
            );
            prop_assert!(!out.chars().any(char::is_control));
        }
    }
}
