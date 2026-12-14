//! Token expressions as written in `themes/tokens.toml` and `themes/slots/*.toml`.
//!
//! ```text
//! expr  = "@" name                      another token
//!       | "#000000" | "#ffffff"         neutral black or white (no other literal colour)
//!       | "mix(" expr "," expr "," number ["," number] ")"
//!       | "toward(" expr "," expr "," number ")"
//!       | "alpha(" expr "," number ")"
//!       | "ink(" name ")" | "hl(" name ")" | "swatch(" name ")"
//!       | name                          a palette colour or a role of the variant's [slots]
//! name  = [A-Za-z0-9_.-]+
//! ```

use super::colour::Rgb8;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A palette colour or a slot (role) name.
    Name(String),
    /// Another token.
    Token(String),
    /// Neutral black or white.
    Neutral(Rgb8),
    /// `a` and `b` mixed with share `t` of `b`; the resolver may lower `t` down to `min`.
    Mix {
        a: Box<Expr>,
        b: Box<Expr>,
        t: f64,
        min: Option<f64>,
    },
    /// `a` mixed toward `b` until the contrast against `a` reaches `ratio`.
    Toward {
        a: Box<Expr>,
        b: Box<Expr>,
        ratio: f64,
    },
    /// `a` at opacity `alpha`.
    Alpha { a: Box<Expr>, alpha: f64 },
    /// House ink of the variant's paper tone.
    Ink(String),
    /// House highlighter of the variant's paper tone.
    Highlighter(String),
    /// House highlighter's bright base colour (the light set), the same in every tone: what a
    /// picker shows so the pen reads as its name (owner decision E8).
    Swatch(String),
}

#[derive(Debug, PartialEq)]
enum Lexeme {
    Word(String),
    At,
    Hash(String),
    Open,
    Close,
    Comma,
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')
}

fn lex(text: &str) -> Result<Vec<Lexeme>, String> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            ' ' | '\t' => {}
            '@' => out.push(Lexeme::At),
            '(' => out.push(Lexeme::Open),
            ')' => out.push(Lexeme::Close),
            ',' => out.push(Lexeme::Comma),
            '#' => {
                let mut hex = String::from("#");
                while let Some(&(_, d)) = chars.peek() {
                    if !d.is_ascii_alphanumeric() {
                        break;
                    }
                    hex.push(d);
                    chars.next();
                }
                out.push(Lexeme::Hash(hex));
            }
            c if is_word_char(c) => {
                let mut word = String::from(c);
                while let Some(&(_, d)) = chars.peek() {
                    if !is_word_char(d) {
                        break;
                    }
                    word.push(d);
                    chars.next();
                }
                out.push(Lexeme::Word(word));
            }
            other => return Err(format!("unexpected {other:?} at column {}", i + 1)),
        }
    }
    Ok(out)
}

struct Parser {
    items: Vec<Lexeme>,
    pos: usize,
}

impl Parser {
    fn next(&mut self) -> Option<&Lexeme> {
        let item = self.items.get(self.pos);
        self.pos += 1;
        item
    }

    fn expect(&mut self, want: &Lexeme, what: &str) -> Result<(), String> {
        match self.next() {
            Some(got) if got == want => Ok(()),
            _ => Err(format!("expected {what}")),
        }
    }

    fn number(&mut self) -> Result<f64, String> {
        match self.next() {
            Some(Lexeme::Word(w)) => w
                .parse::<f64>()
                .map_err(|_| format!("expected a number, found {w:?}")),
            _ => Err("expected a number".into()),
        }
    }

    fn word(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Lexeme::Word(w)) => Ok(w.clone()),
            _ => Err("expected a name".into()),
        }
    }

    fn expr(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Lexeme::At) => Ok(Expr::Token(self.word()?)),
            Some(Lexeme::Hash(hex)) => {
                let hex = hex.to_ascii_lowercase();
                match Rgb8::parse(&hex) {
                    Some(c) if c == Rgb8::BLACK || c == Rgb8::WHITE => Ok(Expr::Neutral(c)),
                    _ => Err(format!(
                        "literal colour {hex}: only #000000 and #ffffff may appear outside a palette"
                    )),
                }
            }
            Some(Lexeme::Word(w)) => {
                let w = w.clone();
                if self.items.get(self.pos) != Some(&Lexeme::Open) {
                    if w.parse::<f64>().is_ok() {
                        return Err(format!("expected a colour, found the number {w}"));
                    }
                    return Ok(Expr::Name(w));
                }
                self.pos += 1;
                let expr = match w.as_str() {
                    "mix" => {
                        let a = self.expr()?;
                        self.expect(&Lexeme::Comma, "','")?;
                        let b = self.expr()?;
                        self.expect(&Lexeme::Comma, "','")?;
                        let t = self.number()?;
                        let min = if self.items.get(self.pos) == Some(&Lexeme::Comma) {
                            self.pos += 1;
                            Some(self.number()?)
                        } else {
                            None
                        };
                        if !(0.0..=1.0).contains(&t) || min.is_some_and(|m| !(0.0..=t).contains(&m))
                        {
                            return Err("mix(): shares must satisfy 0 <= min <= t <= 1".into());
                        }
                        Expr::Mix {
                            a: Box::new(a),
                            b: Box::new(b),
                            t,
                            min,
                        }
                    }
                    "toward" => {
                        let a = self.expr()?;
                        self.expect(&Lexeme::Comma, "','")?;
                        let b = self.expr()?;
                        self.expect(&Lexeme::Comma, "','")?;
                        let ratio = self.number()?;
                        if !(1.0..=21.0).contains(&ratio) {
                            return Err(
                                "toward(): the contrast ratio must be between 1 and 21".into()
                            );
                        }
                        Expr::Toward {
                            a: Box::new(a),
                            b: Box::new(b),
                            ratio,
                        }
                    }
                    "alpha" => {
                        let a = self.expr()?;
                        self.expect(&Lexeme::Comma, "','")?;
                        let alpha = self.number()?;
                        if !(0.0..=1.0).contains(&alpha) {
                            return Err("alpha(): opacity must be between 0 and 1".into());
                        }
                        Expr::Alpha {
                            a: Box::new(a),
                            alpha,
                        }
                    }
                    "ink" => Expr::Ink(self.word()?),
                    "hl" => Expr::Highlighter(self.word()?),
                    "swatch" => Expr::Swatch(self.word()?),
                    other => return Err(format!("unknown function {other}()")),
                };
                self.expect(&Lexeme::Close, "')'")?;
                Ok(expr)
            }
            _ => Err("expected a colour expression".into()),
        }
    }
}

/// Parses one expression.
pub fn parse(text: &str) -> Result<Expr, String> {
    let mut parser = Parser {
        items: lex(text)?,
        pos: 0,
    };
    let expr = parser.expr().map_err(|e| format!("{e} in {text:?}"))?;
    if parser.pos != parser.items.len() {
        return Err(format!("unexpected text after the expression in {text:?}"));
    }
    Ok(expr)
}

/// Whether `text` is a bare name (no function, no token reference).
pub fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_word_char) && text.parse::<f64>().is_err()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_form() {
        assert_eq!(parse("base").unwrap(), Expr::Name("base".into()));
        assert_eq!(parse("ui.bg_m1").unwrap(), Expr::Name("ui.bg_m1".into()));
        assert_eq!(parse("@paper").unwrap(), Expr::Token("paper".into()));
        assert_eq!(parse("#FFFFFF").unwrap(), Expr::Neutral(Rgb8::WHITE));
        assert_eq!(
            parse("mix(@surface, @accent, 0.14, 0.08)").unwrap(),
            Expr::Mix {
                a: Box::new(Expr::Token("surface".into())),
                b: Box::new(Expr::Token("accent".into())),
                t: 0.14,
                min: Some(0.08)
            }
        );
        assert_eq!(
            parse("mix(@bg, overlay2, 0.25)").unwrap(),
            Expr::Mix {
                a: Box::new(Expr::Token("bg".into())),
                b: Box::new(Expr::Name("overlay2".into())),
                t: 0.25,
                min: None
            }
        );
        assert_eq!(
            parse("toward(@paper, @text, 1.25)").unwrap(),
            Expr::Toward {
                a: Box::new(Expr::Token("paper".into())),
                b: Box::new(Expr::Token("text".into())),
                ratio: 1.25
            }
        );
        assert_eq!(
            parse("alpha(#000000, 0.5)").unwrap(),
            Expr::Alpha {
                a: Box::new(Expr::Neutral(Rgb8::BLACK)),
                alpha: 0.5
            }
        );
        assert_eq!(parse("ink(teal)").unwrap(), Expr::Ink("teal".into()));
        assert_eq!(
            parse("hl(yellow)").unwrap(),
            Expr::Highlighter("yellow".into())
        );
        assert_eq!(parse("swatch(pink)").unwrap(), Expr::Swatch("pink".into()));
    }

    #[test]
    fn rejects_invented_colours_and_bad_syntax() {
        assert!(
            parse("#2f6f6a")
                .unwrap_err()
                .contains("only #000000 and #ffffff")
        );
        for bad in [
            "",
            "mix(@a, @b)",
            "mix(@a, @b, 1.5)",
            "mix(@a, @b, 0.1, 0.2)",
            "frob(@a)",
            "@",
            "a b",
            "0.5",
            "toward(@a, @b, 0.5)",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn recognises_bare_names() {
        assert!(is_name("surface0") && is_name("ui.bg") && is_name("paper-edge"));
        assert!(!is_name("@x") && !is_name("mix(a, b, 0.1)") && !is_name("0.5") && !is_name(""));
    }
}
