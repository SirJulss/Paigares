//! The own converter from LaTeX maths (the subset KaTeX accepts) to Typst 0.15 maths markup
//! (ADR-0015). Ported from the SP-PDF prototype `spikes/sp-pdf/rust/ownconv` (MIT).
//!
//! - A tokenizer and a small macro expander (`\def`, `\newcommand`, `\let`), as KaTeX has them,
//!   bounded like KaTeX's `maxExpand`.
//! - A recursive-descent parser that builds Typst code pieces directly.
//! - Symbols are written as Unicode characters, never as Typst symbol names, so a renaming in
//!   Typst cannot break old notes.
//! - Every input character is a letter or digit, or it is escaped or mapped, so the output never
//!   holds Typst code the converter did not write itself. Helpers live in [`PRELUDE`].
//!
//! The corpus of 656 formulas (`tests/corpus/formulas.jsonl`) is a golden test on every pull
//! request: at least 99 % convert.

mod symbols;

use std::collections::HashMap;

use symbols::{color_hex, color_macro, is_big_op, named_op, negated, symbol};
use unicode_normalization::UnicodeNormalization;

/// Whether the converter knows `name` (without the backslash) as a symbol, an operator or a
/// colour: the LaTeX project lets such words through.
pub fn known_symbol(name: &str) -> bool {
    symbol(name).is_some()
        || named_op(name).is_some()
        || is_big_op(name)
        || color_macro(name).is_some()
}

/// Typst helpers some converted formulas call (`pgarray`, `pgboxed`, ...). Include once per
/// document, before the first formula.
pub const PRELUDE: &str = include_str!("prelude.typ");

/// Why a formula did not convert. The text names the construct, never the formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvError(pub String);

impl std::error::Error for ConvError {}

impl std::fmt::Display for ConvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

type R<T> = Result<T, ConvError>;

fn err<T>(msg: impl Into<String>) -> R<T> {
    Err(ConvError(msg.into()))
}

/// Limits that keep hostile or broken input cheap (KaTeX has maxExpand = 1000 for the same reason).
const MAX_INPUT_CHARS: usize = 20_000;
const MAX_EXPANSIONS: usize = 1_000;
const MAX_TOKENS: usize = 50_000;
const MAX_OUTPUT_BYTES: usize = 200_000;
/// Deepest nesting of groups and arguments. Handwritten formulas stay far below it; one level
/// costs up to about 45 KiB of stack in an unoptimised build, so 32 levels fit the 2 MiB of a
/// test thread and the 1 MiB of a WASM worker in a release build.
const MAX_DEPTH: usize = 32;

/// Converts one formula to Typst maths markup, without the surrounding `$`. `display` selects
/// display style (block equations).
pub fn convert(src: &str, display: bool) -> R<String> {
    if src.chars().count() > MAX_INPUT_CHARS {
        return err("formula too long");
    }
    let toks = lex(src)?;
    let mut p = Parser {
        toks,
        pos: 0,
        macros: HashMap::new(),
        expansions: 0,
        depth: 0,
        tags: vec![],
        display,
    };
    let root = p.parse_list(Stop::Eof)?;
    if let Some(t) = p.peek()? {
        return err(format!("unexpected {t:?}"));
    }
    let mut root = root;
    // A trailing line break shows nothing in KaTeX; in Typst a final `\` would escape the closing `$`.
    while root.last().is_some_and(|p| p.code == "\\") {
        root.pop();
    }
    let mut code = if display && root.len() == 1 && root[0].lines.is_some() {
        root[0].lines.clone().unwrap()
    } else {
        join(&root)
    };
    for (tag, star) in &p.tags {
        if *star {
            code.push_str(&format!(" #h(2em) {tag}"));
        } else {
            code.push_str(&format!(" #h(2em) \\( {tag} \\)"));
        }
    }
    if code.trim().is_empty() {
        code = "zws".into();
    }
    if code.len() > MAX_OUTPUT_BYTES {
        return err("converted formula too large");
    }
    Ok(code)
}

// ------------------------------------------------------------------------------------------ lexer

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Cmd(String),
    Ch(char),
    Space,
    Open,
    Close,
    Sup,
    Sub,
    Amp,
    Prime,
    Tilde,
    Param(u8),
    Verb(String, bool),
}

fn lex(s: &str) -> R<Vec<Tok>> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        match c {
            '\\' => {
                i += 1;
                if i >= cs.len() {
                    return err("trailing backslash");
                }
                let d = cs[i];
                if d.is_ascii_alphabetic() {
                    let st = i;
                    while i < cs.len() && cs[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let name: String = cs[st..i].iter().collect();
                    if name == "verb" {
                        let star = i < cs.len() && cs[i] == '*';
                        if star {
                            i += 1;
                        }
                        if i >= cs.len() {
                            return err("\\verb without delimiter");
                        }
                        let delim = cs[i];
                        i += 1;
                        let st2 = i;
                        while i < cs.len() && cs[i] != delim {
                            i += 1;
                        }
                        if i >= cs.len() {
                            return err("unterminated \\verb");
                        }
                        out.push(Tok::Verb(cs[st2..i].iter().collect(), star));
                        i += 1;
                        continue;
                    }
                    // A star directly after some commands belongs to the name (\operatorname*, \tag*).
                    let name = if i < cs.len()
                        && cs[i] == '*'
                        && matches!(name.as_str(), "operatorname" | "tag" | "hspace")
                    {
                        i += 1;
                        format!("{name}*")
                    } else {
                        name
                    };
                    while i < cs.len() && cs[i].is_whitespace() {
                        i += 1;
                    }
                    out.push(Tok::Cmd(name));
                } else {
                    i += 1;
                    out.push(Tok::Cmd(if d.is_whitespace() {
                        " ".into()
                    } else {
                        d.to_string()
                    }));
                }
            }
            '%' => {
                while i < cs.len() && cs[i] != '\n' {
                    i += 1;
                }
            }
            '{' => {
                out.push(Tok::Open);
                i += 1;
            }
            '}' => {
                out.push(Tok::Close);
                i += 1;
            }
            '^' => {
                out.push(Tok::Sup);
                i += 1;
            }
            '_' => {
                out.push(Tok::Sub);
                i += 1;
            }
            '&' => {
                out.push(Tok::Amp);
                i += 1;
            }
            '\'' => {
                out.push(Tok::Prime);
                i += 1;
            }
            '~' => {
                out.push(Tok::Tilde);
                i += 1;
            }
            '#' => {
                if i + 1 < cs.len() && cs[i + 1].is_ascii_digit() {
                    out.push(Tok::Param(cs[i + 1] as u8 - b'0'));
                    i += 2;
                } else {
                    out.push(Tok::Ch('#'));
                    i += 1;
                }
            }
            c if c.is_whitespace() => {
                while i < cs.len() && cs[i].is_whitespace() {
                    i += 1;
                }
                if out.last() != Some(&Tok::Space) {
                    out.push(Tok::Space);
                }
            }
            c => {
                out.push(Tok::Ch(c));
                i += 1;
            }
        }
    }
    Ok(out)
}

fn tok_text(t: &Tok) -> String {
    match t {
        Tok::Cmd(c) => format!("\\{c}"),
        Tok::Ch(c) => c.to_string(),
        Tok::Space => " ".into(),
        Tok::Open => "{".into(),
        Tok::Close => "}".into(),
        Tok::Sup => "^".into(),
        Tok::Sub => "_".into(),
        Tok::Amp => "&".into(),
        Tok::Prime => "'".into(),
        Tok::Tilde => "~".into(),
        Tok::Param(d) => format!("#{d}"),
        Tok::Verb(s, _) => s.clone(),
    }
}

// --------------------------------------------------------------------------------------- pieces

/// A piece of emitted Typst math code.
#[derive(Clone, Debug, Default)]
struct P {
    code: String,
    /// Can serve as a script base without `attach`.
    atom: bool,
    /// A large operator or named operator (accepts \limits / \nolimits).
    op: bool,
    /// For an aligned-type environment: the bare lines, used when it is the whole display formula.
    lines: Option<String>,
    /// A symbol that is not a large operator: scripts go to the side, as in KaTeX.
    sym: bool,
}

fn atom(code: impl Into<String>) -> P {
    P {
        code: code.into(),
        atom: true,
        ..Default::default()
    }
}

fn join(ps: &[P]) -> String {
    ps.iter()
        .map(|p| p.code.as_str())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn seq(ps: Vec<P>) -> P {
    let mut ps: Vec<P> = ps.into_iter().filter(|p| !p.code.is_empty()).collect();
    // A line break at the end of a group shows nothing in KaTeX; in Typst a final `\` would
    // escape what follows the argument (`,`, `)` or `$`).
    while ps.last().is_some_and(|p| p.code == "\\") {
        ps.pop();
    }
    if ps.len() == 1 {
        return ps.into_iter().next().unwrap();
    }
    P {
        code: join(&ps),
        atom: false,
        ..Default::default()
    }
}

/// Code for an argument position; never empty (Typst needs content there).
fn arg(p: &P) -> String {
    if p.code.trim().is_empty() {
        "\"\"".into()
    } else {
        p.code.clone()
    }
}

/// A Typst string literal.
fn tstr(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Typst math code for one literal character from the input (outside \left/\right).
fn char_code(c: char) -> R<String> {
    Ok(match c {
        'a'..='z' | 'A'..='Z' | '0'..='9' => c.to_string(),
        '+' | '-' | '=' | '<' | '>' | '.' | '!' | '?' => c.to_string(),
        '*' => "∗".into(),
        ':' => "class(\"relation\", \\:)".into(),
        // Typst spaces a bar by the whitespace around it; KaTeX treats it as an ordinary symbol.
        '|' => "class(\"normal\", |)".into(),
        '‖' => "class(\"normal\", ‖)".into(),
        '/' | '(' | ')' | '[' | ']' | ',' | ';' | '"' | '@' | '`' | '#' | '{' | '}' | '\\'
        | '$' | '_' | '^' | '&' | '\'' | '~' => {
            format!("\\{c}")
        }
        '⟨' | '⟩' | '⌈' | '⌉' | '⌊' | '⌋' | '⟦' | '⟧' | '⟮' | '⟯' => {
            format!("\\{c}")
        }
        c if c.is_control() => return err(format!("control character U+{:04X}", c as u32)),
        c if c.is_ascii() => format!("\\{c}"),
        c => c.to_string(),
    })
}

/// Code for Unicode text from the symbol table (escapes what Typst would treat as syntax).
fn sym_code(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        out.push_str(&char_code(c).unwrap_or_else(|_| c.to_string()));
    }
    out
}

// -------------------------------------------------------------------------------------- parser

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stop {
    Eof,
    Close,
    Right,
    Cell,
    Dollar,
    Bar,
}

#[derive(Clone, Debug)]
struct Macro {
    nargs: usize,
    default: Option<Vec<Tok>>,
    body: Vec<Tok>,
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    macros: HashMap<String, Macro>,
    expansions: usize,
    depth: usize,
    tags: Vec<(String, bool)>,
    display: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum TextStyle {
    Plain,
    Bold,
    Italic,
    Mono,
    Sans,
}

enum TP {
    Str(String, bool),
    Code(String),
}

impl Parser {
    // -------------------------------------------------------------- token stream and macros

    fn expand_head(&mut self) -> R<()> {
        loop {
            let Some(Tok::Cmd(name)) = self.toks.get(self.pos) else {
                return Ok(());
            };
            let Some(m) = self.macros.get(name).cloned() else {
                return Ok(());
            };
            self.expansions += 1;
            if self.expansions > MAX_EXPANSIONS {
                return err("too many macro expansions");
            }
            let start = self.pos;
            self.pos += 1;
            let mut args: Vec<Vec<Tok>> = Vec::new();
            for k in 0..m.nargs {
                if k == 0
                    && let Some(d) = &m.default
                {
                    let opt = self.read_optional_raw()?;
                    args.push(opt.unwrap_or_else(|| d.clone()));
                    continue;
                }
                args.push(self.read_arg_raw()?);
            }
            let mut exp = Vec::new();
            for t in &m.body {
                match t {
                    Tok::Param(d) => exp.extend(
                        args.get((*d as usize).wrapping_sub(1))
                            .cloned()
                            .ok_or_else(|| ConvError("bad macro parameter".into()))?,
                    ),
                    t => exp.push(t.clone()),
                }
            }
            if self.toks.len() - (self.pos - start) + exp.len() > MAX_TOKENS {
                return err("macro expansion too large");
            }
            self.toks.splice(start..self.pos, exp);
            self.pos = start;
        }
    }

    fn peek(&mut self) -> R<Option<Tok>> {
        self.expand_head()?;
        Ok(self.toks.get(self.pos).cloned())
    }

    fn next(&mut self) -> R<Option<Tok>> {
        let t = self.peek()?;
        if t.is_some() {
            self.pos += 1;
        }
        Ok(t)
    }

    fn skip_spaces(&mut self) -> R<()> {
        while matches!(self.toks.get(self.pos), Some(Tok::Space)) {
            self.pos += 1;
        }
        Ok(())
    }

    fn expect_close(&mut self) -> R<()> {
        match self.next()? {
            Some(Tok::Close) => Ok(()),
            t => err(format!("expected }}, got {t:?}")),
        }
    }

    /// Raw tokens of one argument (group without braces, or a single token). No expansion.
    fn read_arg_raw(&mut self) -> R<Vec<Tok>> {
        self.skip_spaces()?;
        match self.toks.get(self.pos).cloned() {
            None => err("missing argument"),
            Some(Tok::Open) => {
                self.pos += 1;
                let st = self.pos;
                let mut depth = 1;
                while depth > 0 {
                    match self.toks.get(self.pos) {
                        None => return err("unbalanced braces"),
                        Some(Tok::Open) => depth += 1,
                        Some(Tok::Close) => depth -= 1,
                        _ => {}
                    }
                    self.pos += 1;
                }
                Ok(self.toks[st..self.pos - 1].to_vec())
            }
            Some(t) => {
                self.pos += 1;
                Ok(vec![t])
            }
        }
    }

    /// Raw tokens of an optional `[...]` argument, if present.
    fn read_optional_raw(&mut self) -> R<Option<Vec<Tok>>> {
        let save = self.pos;
        self.skip_spaces()?;
        if self.toks.get(self.pos) != Some(&Tok::Ch('[')) {
            self.pos = save;
            return Ok(None);
        }
        self.pos += 1;
        let st = self.pos;
        let mut depth = 0;
        loop {
            match self.toks.get(self.pos) {
                None => return err("unterminated optional argument"),
                Some(Tok::Open) => depth += 1,
                Some(Tok::Close) => depth -= 1,
                Some(Tok::Ch(']')) if depth == 0 => break,
                _ => {}
            }
            self.pos += 1;
        }
        let v = self.toks[st..self.pos].to_vec();
        self.pos += 1;
        Ok(Some(v))
    }

    fn raw_string(toks: &[Tok]) -> String {
        toks.iter()
            .map(tok_text)
            .collect::<String>()
            .trim()
            .to_string()
    }

    fn read_string_arg(&mut self) -> R<String> {
        let t = self.read_arg_raw()?;
        Ok(Self::raw_string(&t))
    }

    /// Reads a macro name argument: `\foo` or `{\foo}`.
    fn read_cs_name(&mut self) -> R<String> {
        let t = self.read_arg_raw()?;
        match t.as_slice() {
            [Tok::Cmd(n)] => Ok(n.clone()),
            _ => err("expected a control sequence"),
        }
    }

    // ------------------------------------------------------------------------------- lists

    fn is_stop(t: &Tok, stop: Stop) -> bool {
        if *t == Tok::Close {
            return true;
        }
        match stop {
            Stop::Eof | Stop::Close => false,
            Stop::Right => matches!(t, Tok::Cmd(c) if c == "right" || c == "middle"),
            Stop::Cell => {
                matches!(t, Tok::Amp)
                    || matches!(t, Tok::Cmd(c) if c == "\\" || c == "cr" || c == "end")
            }
            Stop::Dollar => *t == Tok::Ch('$'),
            Stop::Bar => *t == Tok::Ch('|') || matches!(t, Tok::Cmd(c) if c == "|"),
        }
    }

    fn parse_list(&mut self, stop: Stop) -> R<Vec<P>> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return err("nesting too deep");
        }
        let mut out: Vec<P> = Vec::new();
        loop {
            self.skip_spaces()?;
            let Some(t) = self.peek()? else { break };
            if Self::is_stop(&t, stop) {
                break;
            }
            if let Tok::Cmd(c) = &t {
                let c = c.clone();
                // Infix commands split the current list.
                if matches!(
                    c.as_str(),
                    "over" | "choose" | "atop" | "brace" | "brack" | "above"
                ) {
                    self.pos += 1;
                    if c == "above" {
                        self.read_dimen()?;
                    }
                    let right = self.parse_list(stop)?;
                    let (l, r) = (arg(&seq(out)), arg(&seq(right)));
                    let code = match c.as_str() {
                        "over" | "above" => format!("frac({l}, {r})"),
                        "choose" => format!("binom({l}, {r})"),
                        "atop" => format!("mat(delim: #none, {l}; {r};)"),
                        "brace" => format!("mat(delim: \"{{\", {l}; {r};)"),
                        _ => format!("mat(delim: \"[\", {l}; {r};)"),
                    };
                    self.depth -= 1;
                    return Ok(vec![atom(code)]);
                }
                // Switches apply to the rest of the current group.
                if let Some(p) = self.switch(&c, stop)? {
                    out.push(p);
                    break;
                }
            }
            if let Some(p) = self.parse_scripted()? {
                out.push(p);
            }
        }
        self.depth -= 1;
        Ok(out)
    }

    /// Handles style, font, size and colour switches; returns the styled rest of the group.
    fn switch(&mut self, c: &str, stop: Stop) -> R<Option<P>> {
        let wrap: String = match c {
            "displaystyle" => "display".into(),
            "textstyle" => "inline".into(),
            "scriptstyle" => "script".into(),
            "scriptscriptstyle" => "sscript".into(),
            "rm" => "upright".into(),
            "it" => "italic".into(),
            "bf" => "BOLD".into(),
            "sf" => "sans".into(),
            "tt" => "mono".into(),
            "cal" => "cal".into(),
            "frak" => "frak".into(),
            "tiny" | "scriptsize" | "footnotesize" | "small" | "normalsize" | "large" | "Large"
            | "LARGE" | "huge" | "Huge" => {
                format!("SIZE{}", size_em(c))
            }
            "color" => {
                self.pos += 1;
                let col = self.color_arg()?;
                let rest = self.parse_list(stop)?;
                return Ok(Some(atom(format!(
                    "#text(fill: {col}, ${}$)",
                    arg(&seq(rest))
                ))));
            }
            _ => return Ok(None),
        };
        self.pos += 1;
        let rest = self.parse_list(stop)?;
        if rest.is_empty() {
            return Ok(Some(P::default()));
        }
        let body = arg(&seq(rest));
        Ok(Some(atom(if wrap == "BOLD" {
            format!("bold(upright({body}))")
        } else if let Some(s) = wrap.strip_prefix("SIZE") {
            format!("#text(size: {s}em, ${body}$)")
        } else {
            format!("{wrap}({body})")
        })))
    }

    // ------------------------------------------------------------------------ scripts, atoms

    fn parse_scripted(&mut self) -> R<Option<P>> {
        let base = match self.peek()? {
            Some(Tok::Sup) | Some(Tok::Sub) | Some(Tok::Prime) => Some(atom("zws")),
            _ => self.parse_atom()?,
        };
        let Some(base) = base else { return Ok(None) };
        let mut sup: Option<P> = None;
        let mut sub: Option<P> = None;
        let mut primes = 0usize;
        let mut limits: Option<bool> = None;
        loop {
            self.skip_spaces()?;
            match self.peek()? {
                Some(Tok::Sup) => {
                    self.pos += 1;
                    if sup.is_some() {
                        return err("double superscript");
                    }
                    sup = Some(self.parse_script_arg()?);
                }
                Some(Tok::Sub) => {
                    self.pos += 1;
                    if sub.is_some() {
                        return err("double subscript");
                    }
                    sub = Some(self.parse_script_arg()?);
                }
                Some(Tok::Prime) if sup.is_none() => {
                    self.pos += 1;
                    primes += 1;
                }
                Some(Tok::Cmd(c)) if c == "limits" || c == "nolimits" => {
                    self.pos += 1;
                    limits = Some(c == "limits");
                }
                Some(Tok::Cmd(c)) if c == "displaylimits" => {
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if sup.is_none() && sub.is_none() && primes == 0 && limits.is_none() {
            return Ok(Some(base));
        }
        let mut code = match limits {
            Some(true) => format!("limits({})", arg(&base)),
            Some(false) => format!("scripts({})", arg(&base)),
            None if base.sym && (sup.is_some() || sub.is_some()) => {
                format!("scripts({})", arg(&base))
            }
            None => base.code.clone(),
        };
        let base_atom =
            base.atom || limits.is_some() || (base.sym && (sup.is_some() || sub.is_some()));
        if primes > 0 {
            if base_atom {
                code.push_str(&"'".repeat(primes));
            } else {
                let pr = "′".repeat(primes);
                sup = Some(match sup {
                    Some(s) => P {
                        code: format!("{pr} {}", s.code),
                        ..Default::default()
                    },
                    None => atom(pr),
                });
            }
        }
        if sup.is_none() && sub.is_none() {
            return Ok(Some(P {
                code,
                atom: false,
                ..Default::default()
            }));
        }
        let code = if base_atom {
            let mut s = code;
            if let Some(b) = &sub {
                s.push_str(&format!("_({})", arg(b)));
            }
            if let Some(t) = &sup {
                s.push_str(&format!("^({})", arg(t)));
            }
            s
        } else {
            let mut s = format!(
                "attach({}",
                arg(&P {
                    code,
                    ..Default::default()
                })
            );
            if let Some(t) = &sup {
                s.push_str(&format!(", t: {}", arg(t)));
            }
            if let Some(b) = &sub {
                s.push_str(&format!(", b: {}", arg(b)));
            }
            s.push(')');
            s
        };
        Ok(Some(P {
            code,
            atom: false,
            ..Default::default()
        }))
    }

    /// The argument of ^ or _ : a group, or exactly one token (with its own arguments).
    fn parse_script_arg(&mut self) -> R<P> {
        self.skip_spaces()?;
        match self.peek()? {
            Some(Tok::Open) => {
                self.pos += 1;
                let l = self.parse_list(Stop::Close)?;
                self.expect_close()?;
                Ok(seq(l))
            }
            Some(Tok::Ch(c)) => {
                self.pos += 1;
                Ok(atom(char_code(c)?))
            }
            Some(Tok::Cmd(_)) => Ok(self.parse_atom()?.unwrap_or_default()),
            Some(Tok::Tilde) => {
                self.pos += 1;
                Ok(atom("#h(0.333em)"))
            }
            t => err(format!("bad script argument {t:?}")),
        }
    }

    /// A mandatory argument in math mode: a group or one token.
    fn parse_arg(&mut self) -> R<P> {
        self.parse_script_arg()
    }

    /// One atom. Arguments that are commands recurse through here without a group, so the
    /// nesting limit is kept here as well as in [`Parser::parse_list`].
    fn parse_atom(&mut self) -> R<Option<P>> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return err("nesting too deep");
        }
        let atom = self.parse_atom_inner();
        self.depth -= 1;
        atom
    }

    fn parse_atom_inner(&mut self) -> R<Option<P>> {
        let Some(t) = self.next()? else {
            return err("unexpected end of input");
        };
        match t {
            Tok::Open => {
                let l = self.parse_list(Stop::Close)?;
                self.expect_close()?;
                if l.len() == 1 && l[0].code == "\\," {
                    return Ok(Some(atom("class(\"normal\", \\,)")));
                }
                Ok(Some(seq(l)))
            }
            Tok::Ch(c) if c.is_ascii_digit() => {
                let mut s = c.to_string();
                loop {
                    match self.toks.get(self.pos) {
                        Some(Tok::Ch(d)) if d.is_ascii_digit() => {
                            s.push(*d);
                            self.pos += 1;
                        }
                        Some(Tok::Ch('.'))
                            if matches!(self.toks.get(self.pos + 1), Some(Tok::Ch(d)) if d.is_ascii_digit())
                                && !s.contains('.') =>
                        {
                            s.push('.');
                            self.pos += 1;
                        }
                        _ => break,
                    }
                }
                Ok(Some(atom(s)))
            }
            Tok::Ch('$') => err("$ in math mode"),
            Tok::Ch(c) => Ok(Some(atom(char_code(c)?))),
            Tok::Tilde => Ok(Some(atom("#h(0.333em)"))),
            Tok::Verb(s, star) => {
                let s = if star { s.replace(' ', "␣") } else { s };
                Ok(Some(atom(format!("mono({})", tstr(&s)))))
            }
            Tok::Cmd(name) => self.command(&name),
            Tok::Close => err("unexpected }"),
            Tok::Amp => err("unexpected &"),
            Tok::Param(_) => err("unexpected macro parameter"),
            Tok::Space => Ok(None),
            Tok::Sup | Tok::Sub | Tok::Prime => err("unexpected script"),
        }
    }

    // ---------------------------------------------------------------------------- commands

    fn command(&mut self, name: &str) -> R<Option<P>> {
        match name {
            "lvert" => return Ok(Some(atom("class(\"opening\", |)"))),
            "rvert" => return Ok(Some(atom("class(\"closing\", |)"))),
            "lVert" => return Ok(Some(atom("class(\"opening\", ‖)"))),
            "rVert" => return Ok(Some(atom("class(\"closing\", ‖)"))),
            _ => {}
        }
        // Symbols first (the large table).
        if let Some(s) = symbol(name) {
            let mut p = atom(sym_code(s));
            p.op = is_big_op(name);
            p.sym = !p.op;
            return Ok(Some(p));
        }
        if let Some((text, lim)) = named_op(name) {
            let mut p = atom(if lim {
                format!("op({}, limits: #true)", tstr(text))
            } else {
                format!("op({})", tstr(text))
            });
            p.op = true;
            return Ok(Some(p));
        }
        if let Some(hex) = color_macro(name) {
            let body = self.parse_arg()?;
            return Ok(Some(atom(format!(
                "#text(fill: rgb(\"{hex}\"), ${}$)",
                arg(&body)
            ))));
        }
        let p = match name {
            // control symbols
            "{" => atom("\\{"),
            "}" => atom("\\}"),
            "|" => atom("class(\"normal\", ‖)"),
            "$" => atom("\\$"),
            "%" => atom("%"),
            "#" => atom("\\#"),
            "&" => atom("\\&"),
            "_" => atom("\\_"),
            "/" => atom("zws"),
            // spacing
            "," | "thinspace" => atom("#h(0.1667em)"),
            ":" | ">" | "medspace" => atom("#h(0.2222em)"),
            ";" | "thickspace" => atom("#h(0.2778em)"),
            "!" | "negthinspace" => atom("#h(-0.1667em)"),
            "negmedspace" => atom("#h(-0.2222em)"),
            "negthickspace" => atom("#h(-0.2778em)"),
            " " | "space" | "nobreakspace" => atom("#h(0.333em)"),
            "enspace" => atom("#h(0.5em)"),
            "quad" => atom("#h(1em)"),
            "qquad" => atom("#h(2em)"),
            "hspace" | "hspace*" | "mspace" => {
                let d = self.read_string_arg()?;
                atom(format!("#h({})", dimen(&d)?))
            }
            "kern" | "mkern" | "hskip" | "mskip" => {
                let d = self.read_dimen()?;
                atom(format!("#h({})", dimen(&d)?))
            }
            // things that produce nothing
            "nonumber" | "notag" | "relax" | "nobreak" | "allowbreak" | "displaylimits"
            | "global" | "long" | "protect" | "ignorespaces" | "limits" | "nolimits" => {
                return Ok(None);
            }
            "label" => {
                self.read_arg_raw()?;
                return Ok(None);
            }
            "tag" | "tag*" => {
                let t = self.text_arg(TextStyle::Plain)?;
                self.tags.push((t.code, name == "tag*"));
                return Ok(None);
            }
            "\\" | "cr" | "newline" => {
                if name == "\\" {
                    self.read_optional_raw()?;
                }
                atom("\\")
            }
            // macros
            "def" | "gdef" | "edef" | "xdef" => {
                self.skip_spaces()?;
                let Some(Tok::Cmd(n)) = self.toks.get(self.pos).cloned() else {
                    return err("\\def without name");
                };
                self.pos += 1;
                let mut nargs = 0;
                while let Some(Tok::Param(d)) = self.toks.get(self.pos) {
                    nargs = nargs.max(*d as usize);
                    self.pos += 1;
                }
                let body = self.read_arg_raw()?;
                self.macros.insert(
                    n,
                    Macro {
                        nargs,
                        default: None,
                        body,
                    },
                );
                return Ok(None);
            }
            "newcommand" | "renewcommand" | "providecommand" => {
                let n = self.read_cs_name()?;
                let nargs = match self.read_optional_raw()? {
                    Some(t) => Self::raw_string(&t)
                        .parse::<usize>()
                        .map_err(|_| ConvError("bad argument count".into()))?,
                    None => 0,
                };
                let default = if nargs > 0 {
                    self.read_optional_raw()?
                } else {
                    None
                };
                let body = self.read_arg_raw()?;
                if name != "providecommand" || !self.macros.contains_key(&n) {
                    self.macros.insert(
                        n,
                        Macro {
                            nargs,
                            default,
                            body,
                        },
                    );
                }
                return Ok(None);
            }
            "let" => {
                let n = self.read_cs_name()?;
                self.skip_spaces()?;
                if self.toks.get(self.pos) == Some(&Tok::Ch('=')) {
                    self.pos += 1;
                }
                self.skip_spaces()?;
                let target = self
                    .toks
                    .get(self.pos)
                    .cloned()
                    .ok_or_else(|| ConvError("\\let without target".into()))?;
                self.pos += 1;
                self.macros.insert(
                    n,
                    Macro {
                        nargs: 0,
                        default: None,
                        body: vec![target],
                    },
                );
                return Ok(None);
            }
            // fractions and roots
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                if name == "cfrac" {
                    self.read_optional_raw()?;
                }
                let a = self.parse_arg()?;
                let b = self.parse_arg()?;
                let f = format!("frac({}, {})", arg(&a), arg(&b));
                atom(match name {
                    "dfrac" | "cfrac" => format!("display({f})"),
                    "tfrac" => format!("inline({f})"),
                    _ => f,
                })
            }
            "binom" | "dbinom" | "tbinom" => {
                let a = self.parse_arg()?;
                let b = self.parse_arg()?;
                let f = format!("binom({}, {})", arg(&a), arg(&b));
                atom(match name {
                    "dbinom" => format!("display({f})"),
                    "tbinom" => format!("inline({f})"),
                    _ => f,
                })
            }
            "genfrac" => {
                let l = self.read_arg_raw()?;
                let r = self.read_arg_raw()?;
                let thick = self.read_string_arg()?;
                let style = self.read_string_arg()?;
                let a = self.parse_arg()?;
                let b = self.parse_arg()?;
                let num: String = thick
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                let core =
                    if !num.is_empty() && num.parse::<f64>().map(|v| v == 0.0).unwrap_or(false) {
                        format!("mat(delim: #none, {}; {};)", arg(&a), arg(&b))
                    } else {
                        format!("frac({}, {})", arg(&a), arg(&b))
                    };
                let (dl, dr) = (self.delim_from(&l)?, self.delim_from(&r)?);
                let core = if dl.is_empty() && dr.is_empty() {
                    core
                } else {
                    format!("lr({dl} {core} {dr})")
                };
                atom(match style.as_str() {
                    "0" => format!("display({core})"),
                    "1" => format!("inline({core})"),
                    "2" => format!("script({core})"),
                    "3" => format!("sscript({core})"),
                    _ => core,
                })
            }
            "sqrt" => {
                let idx = match self.read_optional_raw()? {
                    Some(t) => Some(self.sub_parse(t)?),
                    None => None,
                };
                let body = self.parse_arg()?;
                match idx {
                    Some(i) => atom(format!("root({}, {})", arg(&i), arg(&body))),
                    None => atom(format!("sqrt({})", arg(&body))),
                }
            }
            // delimiters
            "left" => self.left_right()?,
            "right" | "middle" => return err(format!("unexpected \\{name}")),
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl" | "biggl" | "Biggl" | "bigr"
            | "Bigr" | "biggr" | "Biggr" | "bigm" | "Bigm" | "biggm" | "Biggm" => {
                let d = self.read_delim()?;
                let size = match name.trim_end_matches(['l', 'r', 'm']) {
                    "big" => "1.2em",
                    "Big" => "1.8em",
                    "bigg" => "2.4em",
                    _ => "3em",
                };
                if d.is_empty() {
                    atom("#h(0.12em)".to_string())
                } else {
                    let class = match name.chars().last() {
                        Some('l') => "opening",
                        Some('r') => "closing",
                        Some('m') => "relation",
                        _ => "normal",
                    };
                    atom(format!("class(\"{class}\", lr({d}, size: #{size}))"))
                }
            }
            // accents
            "hat" | "widehat" => self.wrap1("hat")?,
            "check" | "widecheck" => self.wrap1("caron")?,
            "tilde" | "widetilde" => self.wrap1("tilde")?,
            "bar" => self.wrap1("macron")?,
            "overline" => self.wrap1("overline")?,
            "underline" | "underbar" | "underlinesegment" => self.wrap1("underline")?,
            "overlinesegment" => self.wrap1("overline")?,
            "vec" | "overrightarrow" => self.wrap1("arrow")?,
            "overleftarrow" => self.wrap1("arrow.l")?,
            "overleftrightarrow" => self.wrap1("arrow.l.r")?,
            "overrightharpoon" => self.wrap1("harpoon")?,
            "overleftharpoon" => self.wrap1("harpoon.lt")?,
            "Overrightarrow" => {
                let b = self.parse_arg()?;
                atom(format!("accent({}, ⇒)", arg(&b)))
            }
            "dot" => self.wrap1("dot")?,
            "ddot" => self.wrap1("dot.double")?,
            "dddot" => self.wrap1("dot.triple")?,
            "ddddot" => self.wrap1("dot.quad")?,
            "acute" => self.wrap1("acute")?,
            "grave" => self.wrap1("grave")?,
            "breve" => self.wrap1("breve")?,
            "mathring" => self.wrap1("circle")?,
            "overgroup" => self.wrap1("overparen")?,
            "undergroup" => self.wrap1("underparen")?,
            "utilde" => {
                let b = self.parse_arg()?;
                atom(format!("limits({})_(tilde(zws))", arg(&b)))
            }
            "underleftarrow" | "underrightarrow" | "underleftrightarrow" => {
                let b = self.parse_arg()?;
                let a = match name {
                    "underleftarrow" => "←",
                    "underrightarrow" => "→",
                    _ => "↔",
                };
                atom(format!("limits({})_(stretch({a}))", arg(&b)))
            }
            "overbrace" | "underbrace" | "overbracket" | "underbracket" => {
                let b = self.parse_arg()?;
                let want = if name.starts_with("over") {
                    Tok::Sup
                } else {
                    Tok::Sub
                };
                self.skip_spaces()?;
                let label = if self.peek()? == Some(want) {
                    self.pos += 1;
                    Some(self.parse_script_arg()?)
                } else {
                    None
                };
                match label {
                    Some(l) => atom(format!("{name}({}, {})", arg(&b), arg(&l))),
                    None => atom(format!("{name}({})", arg(&b))),
                }
            }
            "overset" | "underset" | "stackrel" => {
                let a = self.parse_arg()?;
                let b = self.parse_arg()?;
                let core = if name == "underset" {
                    format!("limits({})_({})", arg(&b), arg(&a))
                } else {
                    format!("limits({})^({})", arg(&b), arg(&a))
                };
                atom(if name == "stackrel" {
                    format!("class(\"relation\", {core})")
                } else {
                    core
                })
            }
            "xrightarrow" | "xleftarrow" | "xleftrightarrow" | "xRightarrow" | "xLeftarrow"
            | "xLeftrightarrow" | "xhookrightarrow" | "xhookleftarrow" | "xmapsto"
            | "xrightharpoonup" | "xrightharpoondown" | "xleftharpoonup" | "xleftharpoondown"
            | "xrightleftharpoons" | "xleftrightharpoons" | "xtwoheadrightarrow"
            | "xtwoheadleftarrow" | "xlongequal" | "xtofrom" | "xrightleftarrows"
            | "xrightequilibrium" | "xleftequilibrium" => {
                let below = match self.read_optional_raw()? {
                    Some(t) => Some(self.sub_parse(t)?),
                    None => None,
                };
                let above = self.parse_arg()?;
                let glyph = match name {
                    "xrightarrow" => "→",
                    "xleftarrow" => "←",
                    "xleftrightarrow" => "↔",
                    "xRightarrow" => "⇒",
                    "xLeftarrow" => "⇐",
                    "xLeftrightarrow" => "⇔",
                    "xhookrightarrow" => "↪",
                    "xhookleftarrow" => "↩",
                    "xmapsto" => "↦",
                    "xrightharpoonup" => "⇀",
                    "xrightharpoondown" => "⇁",
                    "xleftharpoonup" => "↼",
                    "xleftharpoondown" => "↽",
                    "xrightleftharpoons" | "xrightequilibrium" => "⇌",
                    "xleftrightharpoons" | "xleftequilibrium" => "⇋",
                    "xtwoheadrightarrow" => "↠",
                    "xtwoheadleftarrow" => "↞",
                    "xlongequal" => "=",
                    _ => "⇄",
                };
                let mut s = format!("stretch({glyph}, size: #(100% + 0.8em))");
                if let Some(b) = below
                    && !b.code.is_empty()
                {
                    s.push_str(&format!("_({})", b.code));
                }
                if !above.code.is_empty() {
                    s.push_str(&format!("^({})", above.code));
                }
                atom(format!("class(\"relation\", limits({s}))"))
            }
            // boxes and decorations
            "boxed" => {
                let b = self.parse_arg()?;
                atom(format!("#pgboxed($display({})$)", arg(&b)))
            }
            "fbox" => {
                let t = self.text_arg(TextStyle::Plain)?;
                atom(format!("#pgboxed(${}$)", arg(&t)))
            }
            "colorbox" => {
                let c = self.color_arg()?;
                let t = self.text_arg(TextStyle::Plain)?;
                atom(format!("#pgboxed(fill: {c}, stroke: none, ${}$)", arg(&t)))
            }
            "fcolorbox" => {
                let b = self.color_arg()?;
                let f = self.color_arg()?;
                let t = self.text_arg(TextStyle::Plain)?;
                atom(format!(
                    "#pgboxed(fill: {f}, stroke: 0.04em + {b}, ${}$)",
                    arg(&t)
                ))
            }
            "cancel" => self.wrap1("cancel")?,
            "bcancel" => {
                let b = self.parse_arg()?;
                atom(format!("cancel(inverted: #true, {})", arg(&b)))
            }
            "xcancel" => {
                let b = self.parse_arg()?;
                atom(format!("cancel(cross: #true, {})", arg(&b)))
            }
            "sout" => {
                let t = self.text_arg(TextStyle::Plain)?;
                atom(format!("#strike(${}$)", arg(&t)))
            }
            "not" => self.not()?,
            "phantom" | "hphantom" | "vphantom" => {
                let b = self.parse_arg()?;
                let extra = match name {
                    "hphantom" => ", h: false",
                    "vphantom" => ", w: false",
                    _ => "",
                };
                atom(format!("#pghide(${}${extra})", arg(&b)))
            }
            "mathstrut" | "strut" => atom("#pghide($\\($, w: false)"),
            "smash" => {
                self.read_optional_raw()?;
                self.parse_arg()?
            }
            "llap" | "rlap" | "clap" | "mathllap" | "mathrlap" | "mathclap" => {
                let b = if name.starts_with("math") {
                    self.parse_arg()?
                } else {
                    self.text_arg(TextStyle::Plain)?
                };
                let side = &name[name.len() - 4..name.len() - 3];
                atom(format!("#pglap(${}$, \"{side}\")", arg(&b)))
            }
            "raisebox" => {
                let d = self.read_string_arg()?;
                let t = self.text_arg(TextStyle::Plain)?;
                atom(format!("#box(move(dy: -{}, ${}$))", dimen(&d)?, arg(&t)))
            }
            "vcenter" | "ensuremath" | "mathnormal" | "hbox" => {
                if name == "hbox" {
                    self.text_arg(TextStyle::Plain)?
                } else {
                    self.parse_arg()?
                }
            }
            "rule" => {
                let raise = self.read_optional_raw()?;
                let w = self.read_string_arg()?;
                let h = self.read_string_arg()?;
                let r = match raise {
                    Some(t) => format!(", raise: -{}", dimen(&Self::raw_string(&t))?),
                    None => String::new(),
                };
                atom(format!("#pgrule({}, {}{r})", dimen(&w)?, dimen(&h)?))
            }
            "reflectbox" => {
                let t = self.text_arg(TextStyle::Plain)?;
                atom(format!("#scale(x: -100%, reflow: true, ${}$)", arg(&t)))
            }
            "mathreflectbox" => {
                let b = self.parse_arg()?;
                atom(format!("#scale(x: -100%, reflow: true, ${}$)", arg(&b)))
            }
            // links, html, graphics
            "href" => {
                self.read_arg_raw()?;
                self.parse_arg()?
            }
            "url" => {
                let u = self.read_string_arg()?;
                atom(format!("mono({})", tstr(&u)))
            }
            "htmlId" | "htmlClass" | "htmlStyle" | "htmlData" => {
                self.read_arg_raw()?;
                self.parse_arg()?
            }
            "includegraphics" => {
                self.read_optional_raw()?;
                self.read_arg_raw()?;
                atom("#box(width: 0.9em, height: 0.9em, stroke: 0.04em)")
            }
            // fonts
            "mathbb" | "Bbb" => self.wrap1("bb")?,
            "mathcal" => self.wrap1("cal")?,
            "mathscr" => self.wrap1("scr")?,
            "mathfrak" => self.wrap1("frak")?,
            "mathsf" | "textsfmath" => self.wrap1("sans")?,
            "mathtt" => self.wrap1("mono")?,
            "mathrm" => self.wrap1("upright")?,
            "mathit" => self.wrap1("italic")?,
            "mathsfit" => {
                let b = self.parse_arg()?;
                atom(format!("sans(italic({}))", arg(&b)))
            }
            "mathbf" | "bold" => {
                let b = self.parse_arg()?;
                atom(format!("bold(upright({}))", arg(&b)))
            }
            "boldsymbol" | "bm" | "pmb" => self.wrap1("bold")?,
            "text" | "textrm" | "textnormal" | "textup" | "textmd" | "mbox" => {
                self.text_arg(TextStyle::Plain)?
            }
            "textbf" => self.text_arg(TextStyle::Bold)?,
            "textit" | "emph" | "textsl" => self.text_arg(TextStyle::Italic)?,
            "texttt" => self.text_arg(TextStyle::Mono)?,
            "textsf" => self.text_arg(TextStyle::Sans)?,
            // classes and operators
            "mathrel" => self.class1("relation")?,
            "mathbin" => self.class1("binary")?,
            "mathord" | "mathinner" => self.class1("normal")?,
            "mathopen" => self.class1("opening")?,
            "mathclose" => self.class1("closing")?,
            "mathpunct" => self.class1("punctuation")?,
            "mathop" => {
                let b = self.parse_arg()?;
                let mut p = atom(format!("op({}, limits: #true)", arg(&b)));
                p.op = true;
                p
            }
            "operatorname" | "operatorname*" => {
                let b = self.parse_arg()?;
                let mut p = atom(if name.ends_with('*') {
                    format!("op(upright({}), limits: #true)", arg(&b))
                } else {
                    format!("op(upright({}))", arg(&b))
                });
                p.op = true;
                p
            }
            "intop" => {
                let mut p = atom("limits(∫)");
                p.op = true;
                p
            }
            "colon" => atom("class(\"punctuation\", \\:)"),
            "bmod" => atom("class(\"binary\", upright(m o d))"),
            "pmod" => {
                let b = self.parse_arg()?;
                atom(format!(
                    "#h(1em) \\( upright(m o d) #h(0.3333em) {} \\)",
                    arg(&b)
                ))
            }
            "pod" => {
                let b = self.parse_arg()?;
                atom(format!("#h(1em) \\( {} \\)", arg(&b)))
            }
            "mod" => {
                let b = self.parse_arg()?;
                atom(format!("#h(1em) upright(m o d) #h(0.3333em) {}", arg(&b)))
            }
            // colours
            "textcolor" => {
                let c = self.color_arg()?;
                let b = self.parse_arg()?;
                atom(format!("#text(fill: {c}, ${}$)", arg(&b)))
            }
            // logos and odd KaTeX extras
            "KaTeX" => atom("upright(\"KaTeX\")"),
            "LaTeX" => atom("upright(\"LaTeX\")"),
            "TeX" => atom("upright(\"TeX\")"),
            "angl" => {
                let b = self.parse_arg()?;
                atom(format!("overline({}) \\|", arg(&b)))
            }
            "angln" => atom("overline(n) \\|"),
            "phase" => {
                let b = self.parse_arg()?;
                atom(format!("underline(∠ {})", arg(&b)))
            }
            "Set" | "set" | "Braket" | "braket" => self.braket(name)?,
            "Bra" | "bra" => {
                let b = self.parse_arg()?;
                atom(if name == "Bra" {
                    format!("lr(\\⟨ {} |)", arg(&b))
                } else {
                    format!("\\⟨ {} |", arg(&b))
                })
            }
            "Ket" | "ket" => {
                let b = self.parse_arg()?;
                atom(if name == "Ket" {
                    format!("lr(| {} \\⟩)", arg(&b))
                } else {
                    format!("| {} \\⟩", arg(&b))
                })
            }
            "mathchoice" => {
                let d = self.parse_arg()?;
                let t = self.parse_arg()?;
                self.parse_arg()?;
                self.parse_arg()?;
                if self.display { d } else { t }
            }
            "char" => {
                let s = self.read_dimen()?;
                let n = if let Some(h) = s.strip_prefix('"') {
                    u32::from_str_radix(h, 16).ok()
                } else if let Some(o) = s.strip_prefix('\'') {
                    u32::from_str_radix(o, 8).ok()
                } else {
                    s.parse().ok()
                };
                let c = n
                    .and_then(char::from_u32)
                    .ok_or_else(|| ConvError("bad \\char".into()))?;
                atom(char_code(c)?)
            }
            "substack" => {
                self.skip_spaces()?;
                if self.next()? != Some(Tok::Open) {
                    return err("\\substack needs a group");
                }
                let mut rows: Vec<Vec<String>> = Vec::new();
                loop {
                    let l = self.parse_list(Stop::Cell)?;
                    rows.push(vec![join(&l)]);
                    match self.next()? {
                        Some(Tok::Cmd(c)) if c == "\\" => {}
                        Some(Tok::Close) => break,
                        t => return err(format!("bad \\substack row end {t:?}")),
                    }
                }
                atom(format!(
                    "mat(delim: #none, row-gap: #0.1em, {})",
                    mat_rows(&rows)
                ))
            }
            "begin" => self.env()?,
            "end" => return err("unexpected \\end"),
            "N" | "R" | "Z" | "Q" | "C" | "natnums" | "reals" | "Reals" | "Complex" => {
                let l = match name {
                    "natnums" => "N",
                    "reals" | "Reals" => "R",
                    "Complex" => "C",
                    n => n,
                };
                atom(format!("bb({l})"))
            }
            "Alpha" | "Beta" | "Epsilon" | "Zeta" | "Eta" | "Iota" | "Kappa" | "Mu" | "Nu"
            | "Omicron" | "Rho" | "Tau" | "Chi" => {
                let l = match name {
                    "Alpha" => "A",
                    "Beta" => "B",
                    "Epsilon" => "E",
                    "Zeta" => "Z",
                    "Eta" => "H",
                    "Iota" => "I",
                    "Kappa" => "K",
                    "Mu" => "M",
                    "Nu" => "N",
                    "Omicron" => "O",
                    "Rho" => "P",
                    "Tau" => "T",
                    _ => "X",
                };
                atom(format!("upright({l})"))
            }
            "varGamma" | "varDelta" | "varTheta" | "varLambda" | "varXi" | "varPi" | "varSigma"
            | "varUpsilon" | "varPhi" | "varPsi" | "varOmega" => {
                let s = symbol(&name[3..]).unwrap_or("?");
                atom(format!("italic({s})"))
            }
            _ => return err(format!("unknown command: \\{name}")),
        };
        Ok(Some(p))
    }

    fn wrap1(&mut self, f: &str) -> R<P> {
        let b = self.parse_arg()?;
        Ok(atom(format!("{f}({})", arg(&b))))
    }

    fn class1(&mut self, class: &str) -> R<P> {
        let b = self.parse_arg()?;
        Ok(atom(format!("class(\"{class}\", {})", arg(&b))))
    }

    /// Parses a token list (from an optional argument) in math mode.
    fn sub_parse(&mut self, toks: Vec<Tok>) -> R<P> {
        let mut sub = Parser {
            toks,
            pos: 0,
            macros: self.macros.clone(),
            expansions: self.expansions,
            depth: self.depth,
            tags: vec![],
            display: self.display,
        };
        let l = sub.parse_list(Stop::Eof)?;
        if sub.peek()?.is_some() {
            return err("unbalanced optional argument");
        }
        self.expansions = sub.expansions;
        Ok(seq(l))
    }

    fn not(&mut self) -> R<P> {
        self.skip_spaces()?;
        let next = self.peek()?;
        let base: String = match next {
            Some(Tok::Ch(c)) => {
                self.pos += 1;
                c.to_string()
            }
            Some(Tok::Cmd(n)) if symbol(&n).is_some() => {
                self.pos += 1;
                symbol(&n).unwrap().to_string()
            }
            Some(Tok::Open) => {
                let b = self.parse_arg()?;
                return Ok(atom(format!("cancel(length: #100%, {})", arg(&b))));
            }
            _ => return Ok(atom("\\/")),
        };
        Ok(atom(match negated(&base) {
            Some(n) => sym_code(n),
            None => format!("{}\u{338}", sym_code(&base)),
        }))
    }

    fn braket(&mut self, name: &str) -> R<P> {
        self.skip_spaces()?;
        if self.next()? != Some(Tok::Open) {
            return err("\\Set needs a group");
        }
        let mut parts: Vec<String> = Vec::new();
        loop {
            let l = self.parse_list(Stop::Bar)?;
            parts.push(join(&l));
            match self.next()? {
                Some(Tok::Close) => break,
                Some(_) => parts.push(if name.chars().next().unwrap().is_uppercase() {
                    "mid(|)".into()
                } else {
                    "|".into()
                }),
                None => return err("unterminated \\Set"),
            }
        }
        let (o, c) = if name.eq_ignore_ascii_case("set") {
            ("\\{", "\\}")
        } else {
            ("\\⟨", "\\⟩")
        };
        let body = parts.join(" ");
        Ok(atom(if name.chars().next().unwrap().is_uppercase() {
            format!("lr({o} {body} {c})")
        } else {
            format!("{o} {body} {c}")
        }))
    }

    // ------------------------------------------------------------------------- delimiters

    /// Reads a delimiter after \left, \right, \middle, \big...; returns code for inside lr() ("" for '.').
    fn read_delim(&mut self) -> R<String> {
        self.skip_spaces()?;
        let t = self
            .next()?
            .ok_or_else(|| ConvError("missing delimiter".into()))?;
        self.delim_tok(&t)
    }

    fn delim_from(&mut self, toks: &[Tok]) -> R<String> {
        match toks.iter().find(|t| **t != Tok::Space) {
            None => Ok(String::new()),
            Some(t) => self.delim_tok(t),
        }
    }

    fn delim_tok(&self, t: &Tok) -> R<String> {
        Ok(match t {
            Tok::Ch('.') => String::new(),
            Tok::Ch('(') => "\\(".into(),
            Tok::Ch(')') => "\\)".into(),
            Tok::Ch('[') => "\\[".into(),
            Tok::Ch(']') => "\\]".into(),
            Tok::Ch('|') => "|".into(),
            Tok::Ch('/') => "\\/".into(),
            Tok::Ch('<') => "\\⟨".into(),
            Tok::Ch('>') => "\\⟩".into(),
            Tok::Ch(c) if "⟨⟩⌈⌉⌊⌋‖⟦⟧↑↓↕⇑⇓⇕".contains(*c) => {
                sym_code(&c.to_string())
            }
            Tok::Cmd(c) => match c.as_str() {
                "{" | "lbrace" => "\\{".into(),
                "}" | "rbrace" => "\\}".into(),
                "|" | "Vert" | "lVert" | "rVert" => "‖".into(),
                "vert" | "lvert" | "rvert" => "|".into(),
                "backslash" => "\\\\".into(),
                n => match symbol(n) {
                    Some(s) => sym_code(s),
                    None => return err(format!("unknown delimiter \\{n}")),
                },
            },
            t => return err(format!("bad delimiter {t:?}")),
        })
    }

    fn left_right(&mut self) -> R<P> {
        let open = self.read_delim()?;
        let mut parts: Vec<String> = vec![open];
        loop {
            let body = self.parse_list(Stop::Right)?;
            parts.push(join(&body));
            match self.next()? {
                Some(Tok::Cmd(c)) if c == "middle" => {
                    let d = self.read_delim()?;
                    if !d.is_empty() {
                        parts.push(format!("mid({d})"));
                    }
                }
                Some(Tok::Cmd(c)) if c == "right" => {
                    parts.push(self.read_delim()?);
                    break;
                }
                t => return err(format!("missing \\right, got {t:?}")),
            }
        }
        let inner = parts
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        Ok(atom(if inner.is_empty() {
            "zws".into()
        } else {
            format!("lr({inner})")
        }))
    }

    // ------------------------------------------------------------------------- text mode

    fn text_arg(&mut self, style: TextStyle) -> R<P> {
        self.skip_spaces()?;
        let pieces = if self.peek()? == Some(Tok::Open) {
            self.pos += 1;
            let p = self.parse_text(Stop::Close, style)?;
            self.expect_close()?;
            p
        } else {
            let t = self
                .next()?
                .ok_or_else(|| ConvError("missing text argument".into()))?;
            self.toks.insert(self.pos, Tok::Close);
            self.pos -= 1;
            self.toks[self.pos] = t;
            let p = self.parse_text(Stop::Close, style)?;
            self.expect_close()?;
            p
        };
        let (code, single) = emit_text_p(pieces, style);
        Ok(P {
            code,
            atom: single,
            ..Default::default()
        })
    }

    fn parse_text(&mut self, stop: Stop, style: TextStyle) -> R<Vec<TP>> {
        let mono = style == TextStyle::Mono;
        let mut out: Vec<TP> = Vec::new();
        let mut buf = String::new();
        let flush = |buf: &mut String, out: &mut Vec<TP>| {
            if !buf.is_empty() {
                out.push(TP::Str(std::mem::take(buf), mono));
            }
        };
        while let Some(t) = self.peek()? {
            if t == Tok::Close {
                break;
            }
            if stop == Stop::Dollar && t == Tok::Ch('$') {
                break;
            }
            self.pos += 1;
            match t {
                Tok::Space => {
                    if !buf.ends_with(' ') {
                        buf.push(' ');
                    }
                }
                Tok::Tilde => buf.push('\u{a0}'),
                Tok::Prime => buf.push('\''),
                Tok::Ch('$') => {
                    flush(&mut buf, &mut out);
                    let m = self.parse_list(Stop::Dollar)?;
                    if self.next()? != Some(Tok::Ch('$')) {
                        return err("unterminated $ in text");
                    }
                    out.push(TP::Code(arg(&seq(m))));
                }
                Tok::Ch(c) => buf.push(c),
                Tok::Open => {
                    flush(&mut buf, &mut out);
                    let inner = self.parse_text(Stop::Close, style)?;
                    self.expect_close()?;
                    out.extend(inner);
                }
                Tok::Verb(s, star) => {
                    flush(&mut buf, &mut out);
                    let s = if star { s.replace(' ', "␣") } else { s };
                    out.push(TP::Code(format!("mono({})", tstr(&s))));
                }
                Tok::Cmd(c) => {
                    if let Some(ch) = text_symbol(&c) {
                        buf.push_str(ch);
                        continue;
                    }
                    if let Some(comb) = text_accent(&c) {
                        let base = self.read_arg_raw()?;
                        let base = Self::raw_string(&base);
                        let base = match base.as_str() {
                            "\\i" => "ı".to_string(),
                            "\\j" => "ȷ".to_string(),
                            b => b.to_string(),
                        };
                        let mut chars = base.chars();
                        let first = chars.next().unwrap_or('\u{a0}');
                        let composed: String = format!("{first}{comb}").nfc().collect();
                        buf.push_str(&composed);
                        buf.extend(chars);
                        continue;
                    }
                    flush(&mut buf, &mut out);
                    let sub_style = match c.as_str() {
                        "textbf" | "bf" | "bfseries" => Some(TextStyle::Bold),
                        "textit" | "it" | "emph" | "em" | "itshape" | "textsl" | "sl" => {
                            Some(TextStyle::Italic)
                        }
                        "texttt" | "tt" | "ttfamily" => Some(TextStyle::Mono),
                        "textsf" | "sf" | "sffamily" => Some(TextStyle::Sans),
                        "textrm" | "rm" | "textnormal" | "text" | "textup" | "textmd"
                        | "rmfamily" | "normalfont" | "mbox" | "hbox" => Some(TextStyle::Plain),
                        _ => None,
                    };
                    let is_switch = matches!(
                        c.as_str(),
                        "bf" | "it"
                            | "tt"
                            | "sf"
                            | "rm"
                            | "sl"
                            | "em"
                            | "bfseries"
                            | "itshape"
                            | "ttfamily"
                            | "sffamily"
                            | "rmfamily"
                            | "normalfont"
                    );
                    if let Some(s) = sub_style {
                        let inner = if is_switch {
                            self.parse_text(stop, s)?
                        } else {
                            let a = self.text_arg(s)?;
                            out.push(TP::Code(a.code));
                            continue;
                        };
                        out.push(TP::Code(emit_text(inner, s)));
                        if is_switch {
                            break;
                        }
                        continue;
                    }
                    match c.as_str() {
                        "\\" | "newline" | "cr" => out.push(TP::Code("\\".into())),
                        "quad" => out.push(TP::Code("#h(1em)".into())),
                        "qquad" => out.push(TP::Code("#h(2em)".into())),
                        "," | "thinspace" => out.push(TP::Code("#h(0.1667em)".into())),
                        "hspace" | "hspace*" => {
                            let d = self.read_string_arg()?;
                            out.push(TP::Code(format!("#h({})", dimen(&d)?)));
                        }
                        "kern" => {
                            let d = self.read_dimen()?;
                            out.push(TP::Code(format!("#h({})", dimen(&d)?)));
                        }
                        "textcolor" => {
                            let col = self.color_arg()?;
                            let a = self.text_arg(style)?;
                            out.push(TP::Code(format!("#text(fill: {col}, ${}$)", arg(&a))));
                        }
                        "color" => {
                            let col = self.color_arg()?;
                            let inner = self.parse_text(stop, style)?;
                            out.push(TP::Code(format!(
                                "#text(fill: {col}, ${}$)",
                                emit_text(inner, style)
                            )));
                            break;
                        }
                        "tiny" | "scriptsize" | "footnotesize" | "small" | "normalsize"
                        | "large" | "Large" | "LARGE" | "huge" | "Huge" => {
                            let inner = self.parse_text(stop, style)?;
                            out.push(TP::Code(format!(
                                "#text(size: {}em, ${}$)",
                                size_em(&c),
                                emit_text(inner, style)
                            )));
                            break;
                        }
                        "sout" => {
                            let a = self.text_arg(style)?;
                            out.push(TP::Code(format!("#strike(${}$)", arg(&a))));
                        }
                        "underline" | "overline" => {
                            let a = self.text_arg(style)?;
                            out.push(TP::Code(format!("{c}({})", arg(&a))));
                        }
                        "phantom" | "hphantom" | "vphantom" => {
                            let a = self.text_arg(style)?;
                            let extra = match c.as_str() {
                                "hphantom" => ", h: false",
                                "vphantom" => ", w: false",
                                _ => "",
                            };
                            out.push(TP::Code(format!("#pghide(${}${extra})", arg(&a))));
                        }
                        "url" | "href" => {
                            let u = self.read_string_arg()?;
                            if c == "href" {
                                let a = self.text_arg(style)?;
                                out.push(TP::Code(a.code));
                            } else {
                                out.push(TP::Code(format!("mono({})", tstr(&u))));
                            }
                        }
                        "llap" | "rlap" | "clap" => {
                            let a = self.text_arg(style)?;
                            out.push(TP::Code(a.code));
                        }
                        "relax" | "nobreak" | "allowbreak" => {}
                        _ => return err(format!("unknown text command: \\{c}")),
                    }
                }
                Tok::Sup | Tok::Sub => return err("script in text mode"),
                Tok::Amp => return err("& in text mode"),
                Tok::Param(_) => return err("macro parameter in text"),
                Tok::Close => unreachable!(),
            }
        }
        flush(&mut buf, &mut out);
        Ok(out)
    }

    fn color_arg(&mut self) -> R<String> {
        let s = self.read_string_arg()?;
        let s = s.trim_start_matches('#');
        let hexok = |h: &str| h.chars().all(|c| c.is_ascii_hexdigit());
        if (s.len() == 6 || s.len() == 3) && hexok(s) {
            let full: String = if s.len() == 3 {
                s.chars().flat_map(|c| [c, c]).collect()
            } else {
                s.to_string()
            };
            return Ok(format!("rgb(\"#{full}\")"));
        }
        Ok(format!("rgb(\"{}\")", color_hex(s).unwrap_or("#000000")))
    }

    /// Reads a TeX dimension after \kern etc. (with or without braces).
    fn read_dimen(&mut self) -> R<String> {
        self.skip_spaces()?;
        if self.toks.get(self.pos) == Some(&Tok::Open) {
            return self.read_string_arg();
        }
        let mut s = String::new();
        while let Some(t) = self.toks.get(self.pos) {
            match t {
                Tok::Ch(c)
                    if c.is_ascii_digit()
                        || *c == '.'
                        || *c == '-'
                        || *c == '+'
                        || *c == '"'
                        || (*c == '\'' && s.is_empty()) =>
                {
                    s.push(*c);
                    self.pos += 1;
                }
                Tok::Prime if s.is_empty() => {
                    s.push('\'');
                    self.pos += 1;
                }
                Tok::Ch(c) if c.is_ascii_hexdigit() && s.starts_with('"') => {
                    s.push(*c);
                    self.pos += 1;
                }
                _ => break,
            }
        }
        // unit (two letters), unless this is a \char number
        if !s.starts_with('"') && !s.starts_with('\'') {
            let mut unit = String::new();
            while unit.len() < 2 {
                match self.toks.get(self.pos) {
                    Some(Tok::Ch(c)) if c.is_ascii_alphabetic() => {
                        unit.push(*c);
                        self.pos += 1;
                    }
                    _ => break,
                }
            }
            s.push_str(&unit);
        }
        Ok(s)
    }

    // ----------------------------------------------------------------------- environments

    fn env(&mut self) -> R<P> {
        let name = self.read_string_arg()?;
        match name.as_str() {
            "matrix" | "pmatrix" | "bmatrix" | "Bmatrix" | "vmatrix" | "Vmatrix" | "matrix*"
            | "pmatrix*" | "bmatrix*" | "Bmatrix*" | "vmatrix*" | "Vmatrix*" | "smallmatrix" => {
                let align = if name.ends_with('*') {
                    self.read_optional_raw()?.map(|t| Self::raw_string(&t))
                } else {
                    None
                };
                let (rows, _, _) = self.parse_rows(&name)?;
                let delim = match name.trim_end_matches('*') {
                    "pmatrix" => "\"(\"",
                    "bmatrix" => "\"[\"",
                    "Bmatrix" => "\"{\"",
                    "vmatrix" => "\"|\"",
                    "Vmatrix" => "\"||\"",
                    _ => "#none",
                };
                let mut opts = format!("delim: {delim}, column-gap: #0.9em");
                if let Some(a) = align {
                    opts.push_str(match a.as_str() {
                        "l" => ", align: #left",
                        "r" => ", align: #right",
                        _ => "",
                    });
                }
                let cells = if name == "smallmatrix" {
                    mat_rows_styled(&rows, "script")
                } else {
                    mat_rows(&rows)
                };
                Ok(atom(format!("mat({opts}, {cells})")))
            }
            "array" | "darray" | "subarray" => {
                let cols = self.read_string_arg()?;
                let (rows, hl, dhl) = self.parse_rows(&name)?;
                let rows: Vec<Vec<String>> = if name == "darray" {
                    rows.iter()
                        .map(|r| {
                            r.iter()
                                .map(|c| {
                                    if c.trim().is_empty() {
                                        c.clone()
                                    } else {
                                        format!("display({c})")
                                    }
                                })
                                .collect()
                        })
                        .collect()
                } else {
                    rows
                };
                Ok(atom(array_code(&cols, &rows, &hl, &dhl)))
            }
            "cases" | "dcases" | "rcases" | "drcases" => {
                let (rows, _, _) = self.parse_rows(&name)?;
                let disp = name.starts_with('d');
                let rows: Vec<String> = rows
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|c| {
                                let c = if c.is_empty() {
                                    "\"\"".to_string()
                                } else {
                                    c.clone()
                                };
                                if disp {
                                    format!("display({c})")
                                } else {
                                    format!("inline({c})")
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" & #h(1em) ")
                    })
                    .collect();
                let rev = if name.contains("rcases") {
                    "reverse: #true, "
                } else {
                    ""
                };
                Ok(atom(format!("cases({rev}{})", rows.join(", "))))
            }
            "aligned" | "align" | "align*" | "split" | "gather" | "gather*" | "gathered"
            | "equation" | "equation*" | "multline" | "multline*" | "alignat" | "alignat*"
            | "alignedat" | "flalign" | "flalign*" => {
                let at = name.starts_with("alignat") || name == "alignedat";
                if at {
                    self.read_arg_raw()?;
                }
                let (rows, _, _) = self.parse_rows(&name)?;
                let pairs_gap = !at && !name.starts_with("gather") && !name.starts_with("equation");
                let lines: Vec<String> = rows
                    .iter()
                    .map(|r| {
                        r.iter()
                            .enumerate()
                            .map(|(i, c)| {
                                if pairs_gap && i >= 2 && i % 2 == 0 {
                                    format!("#h(2em) {c}")
                                } else {
                                    c.clone()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" & ")
                    })
                    .collect();
                let lines = lines.join(" \\ ");
                Ok(P {
                    code: format!("#pgaligned($ {lines} $)"),
                    atom: true,
                    lines: Some(lines),
                    ..Default::default()
                })
            }
            _ => err(format!("unknown environment: {name}")),
        }
    }

    /// Rows and cells up to \end{name}; also the row indices that get \hline / \hdashline above.
    #[allow(clippy::type_complexity)]
    fn parse_rows(&mut self, name: &str) -> R<(Vec<Vec<String>>, Vec<usize>, Vec<usize>)> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut hl = Vec::new();
        let mut dhl = Vec::new();
        let mut cur: Vec<String> = Vec::new();
        loop {
            if cur.is_empty() {
                loop {
                    self.skip_spaces()?;
                    match self.peek()? {
                        Some(Tok::Cmd(c)) if c == "hline" => {
                            self.pos += 1;
                            hl.push(rows.len());
                        }
                        Some(Tok::Cmd(c)) if c == "hdashline" => {
                            self.pos += 1;
                            dhl.push(rows.len());
                        }
                        _ => break,
                    }
                }
            }
            let cell = self.parse_list(Stop::Cell)?;
            cur.push(join(&cell));
            match self.next()? {
                Some(Tok::Amp) => {}
                Some(Tok::Cmd(c)) if c == "\\" || c == "cr" => {
                    if c == "\\" {
                        self.read_optional_raw()?;
                    }
                    rows.push(std::mem::take(&mut cur));
                }
                Some(Tok::Cmd(c)) if c == "end" => {
                    let n = self.read_string_arg()?;
                    if n != name {
                        return err(format!("\\begin{{{name}}} ended by \\end{{{n}}}"));
                    }
                    rows.push(std::mem::take(&mut cur));
                    break;
                }
                t => return err(format!("unterminated environment {name}: {t:?}")),
            }
        }
        while rows.len() > 1
            && rows
                .last()
                .is_some_and(|r| r.iter().all(|c| c.trim().is_empty()))
        {
            rows.pop();
        }
        Ok((rows, hl, dhl))
    }
}

/// Matrix rows for mat()/pgarray(). `style` wraps each cell: amsmath and KaTeX set cells in text
/// style, while Typst shrinks them to script style inside inline equations.
fn mat_rows_styled(rows: &[Vec<String>], style: &str) -> String {
    let n = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    let mut out = Vec::new();
    for r in rows {
        let mut cells: Vec<String> = r
            .iter()
            .map(|c| {
                if c.trim().is_empty() {
                    "\"\"".into()
                } else if style.is_empty() {
                    c.clone()
                } else {
                    format!("{style}({c})")
                }
            })
            .collect();
        while cells.len() < n {
            cells.push("\"\"".into());
        }
        out.push(cells.join(", "));
    }
    format!("{};", out.join("; "))
}

fn mat_rows(rows: &[Vec<String>]) -> String {
    mat_rows_styled(rows, "inline")
}

/// array: mat() when all columns share one alignment and rules sit between cells; else pgarray().
fn array_code(cols: &str, rows: &[Vec<String>], hl: &[usize], dhl: &[usize]) -> String {
    let mut aligns: Vec<char> = Vec::new();
    let mut vl: Vec<usize> = Vec::new();
    let mut dvl: Vec<usize> = Vec::new();
    let mut chars = cols.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            'l' | 'c' | 'r' => aligns.push(c),
            'p' | 'm' | 'b' => {
                aligns.push('l');
                if chars.peek() == Some(&'{') {
                    for d in chars.by_ref() {
                        if d == '}' {
                            break;
                        }
                    }
                }
            }
            '|' => vl.push(aligns.len()),
            ':' => dvl.push(aligns.len()),
            '@' | '!' if chars.peek() == Some(&'{') => {
                for d in chars.by_ref() {
                    if d == '}' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    let ncols = aligns
        .len()
        .max(rows.iter().map(|r| r.len()).max().unwrap_or(1));
    let nrows = rows.len();
    let uniform = aligns.windows(2).all(|w| w[0] == w[1]);
    let inner_v = vl.iter().all(|&k| k > 0 && k < ncols);
    let inner_h = hl.iter().all(|&k| k > 0 && k < nrows);
    if uniform && dvl.is_empty() && dhl.is_empty() && inner_v && inner_h {
        let align = match aligns.first() {
            Some('l') => ", align: #left",
            Some('r') => ", align: #right",
            _ => "",
        };
        let mut aug = Vec::new();
        if !hl.is_empty() {
            aug.push(format!(
                "hline: ({},)",
                hl.iter()
                    .map(|k| k.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !vl.is_empty() {
            aug.push(format!(
                "vline: ({},)",
                vl.iter()
                    .map(|k| k.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let aug = if aug.is_empty() {
            String::new()
        } else {
            format!(", augment: #(stroke: 0.04em, {})", aug.join(", "))
        };
        return format!(
            "mat(delim: #none{align}, column-gap: #1em{aug}, {})",
            mat_rows(rows)
        );
    }
    let list = |v: &[usize]| {
        format!(
            "({},)",
            v.iter()
                .map(|k| k.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let colspec: String = cols
        .chars()
        .filter(|c| matches!(c, 'l' | 'c' | 'r' | '|' | ':'))
        .collect();
    let colspec = if colspec.is_empty() {
        "c".to_string()
    } else {
        colspec
    };
    let mut opts = format!("cols: {}", tstr(&colspec));
    if !hl.is_empty() {
        opts.push_str(&format!(", hl: #{}", list(hl)));
    }
    if !dhl.is_empty() {
        opts.push_str(&format!(", dhl: #{}", list(dhl)));
    }
    format!("pgarray({opts}, {})", mat_rows_styled(rows, ""))
}

fn emit_text(pieces: Vec<TP>, style: TextStyle) -> String {
    emit_text_p(pieces, style).0
}

/// Text pieces as Typst math code; the flag says whether the result is a single atom.
fn emit_text_p(mut pieces: Vec<TP>, style: TextStyle) -> (String, bool) {
    // As in `seq`: a trailing line break would escape the closing delimiter.
    while matches!(pieces.last(), Some(TP::Code(c)) if c == "\\") {
        pieces.pop();
    }
    let mut parts: Vec<String> = Vec::new();
    for p in pieces {
        match p {
            TP::Str(s, mono) => {
                let s = if mono {
                    s
                } else {
                    s.replace("---", "—")
                        .replace("--", "–")
                        .replace("``", "“")
                        .replace("''", "”")
                        .replace('`', "‘")
                        .replace('\'', "’")
                };
                parts.push(tstr(&s));
            }
            TP::Code(c) => parts.push(c),
        }
    }
    let single = parts.len() <= 1;
    let body = if parts.is_empty() {
        "\"\"".to_string()
    } else {
        parts.join(" ")
    };
    match style {
        TextStyle::Plain => (body, single),
        TextStyle::Bold => (format!("bold(upright({body}))"), true),
        TextStyle::Italic => (format!("italic({body})"), true),
        TextStyle::Mono => (format!("mono({body})"), true),
        TextStyle::Sans => (format!("sans({body})"), true),
    }
}

fn size_em(c: &str) -> &'static str {
    match c {
        "tiny" => "0.5",
        "scriptsize" => "0.7",
        "footnotesize" => "0.8",
        "small" => "0.9",
        "normalsize" => "1",
        "large" => "1.2",
        "Large" => "1.44",
        "LARGE" => "1.728",
        "huge" => "2.074",
        _ => "2.488",
    }
}

/// A TeX dimension as a Typst length.
fn dimen(s: &str) -> R<String> {
    let s = s.trim();
    let split = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let num = num.trim();
    let v: f64 = if num.is_empty() || num == "-" || num == "+" {
        if num == "-" { -1.0 } else { 1.0 }
    } else {
        num.parse()
            .map_err(|_| ConvError(format!("bad dimension {s}")))?
    };
    Ok(match unit.trim() {
        "em" => format!("{v}em"),
        "ex" => format!("{:.4}em", v * 0.431),
        "mu" => format!("{:.4}em", v / 18.0),
        "pt" => format!("{:.4}pt", v * 72.0 / 72.27),
        "bp" | "px" => format!("{v}pt"),
        "pc" => format!("{:.4}pt", v * 12.0 * 72.0 / 72.27),
        "mm" => format!("{v}mm"),
        "cm" => format!("{v}cm"),
        "in" => format!("{v}in"),
        "dd" => format!("{:.4}pt", v * 1.07),
        "cc" => format!("{:.4}pt", v * 12.84),
        "sp" => format!("{:.6}pt", v / 65536.0),
        "" => format!("{v}pt"),
        u => return err(format!("unknown unit {u}")),
    })
}

fn text_symbol(c: &str) -> Option<&'static str> {
    Some(match c {
        " " | "space" => " ",
        "{" => "{",
        "}" => "}",
        "$" | "textdollar" => "$",
        "%" => "%",
        "&" => "&",
        "#" => "#",
        "_" | "textunderscore" => "_",
        "textbackslash" => "\\",
        "textasciitilde" => "~",
        "textasciicircum" => "^",
        "textbar" => "|",
        "textless" => "<",
        "textgreater" => ">",
        "textendash" => "–",
        "textemdash" => "—",
        "textquoteleft" => "‘",
        "textquoteright" => "’",
        "textquotedblleft" => "“",
        "textquotedblright" => "”",
        "textellipsis" | "ldots" | "dots" => "…",
        "dag" | "textdagger" => "†",
        "ddag" | "textdaggerdbl" => "‡",
        "S" | "textsection" => "§",
        "P" | "textparagraph" => "¶",
        "copyright" | "textcopyright" => "©",
        "pounds" | "textsterling" => "£",
        "maltese" => "✠",
        "degree" | "textdegree" => "°",
        "textregistered" | "circledR" => "®",
        "textbullet" => "•",
        "i" => "ı",
        "j" => "ȷ",
        "ss" => "ß",
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "o" => "ø",
        "O" => "Ø",
        "aa" => "å",
        "AA" => "Å",
        "KaTeX" => "KaTeX",
        "LaTeX" => "LaTeX",
        "TeX" => "TeX",
        "nobreakspace" => "\u{a0}",
        "enspace" => "\u{2002}",
        _ => return None,
    })
}

fn text_accent(c: &str) -> Option<char> {
    Some(match c {
        "'" => '\u{301}',
        "`" => '\u{300}',
        "^" => '\u{302}',
        "~" => '\u{303}',
        "\"" => '\u{308}',
        "=" => '\u{304}',
        "." => '\u{307}',
        "u" => '\u{306}',
        "v" => '\u{30C}',
        "H" => '\u{30B}',
        "r" => '\u{30A}',
        "c" => '\u{327}',
        _ => return None,
    })
}
