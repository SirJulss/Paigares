//! Turn what a model wrote into clean LaTeX.
//!
//! `clean_latex`, `tidy_spacing` and their helpers are from Mathboard by mrcal17
//! (github.com/mrcal17/mathboard, MIT licence, see `LICENSE-mathboard` next to this crate's
//! manifest and THIRD_PARTY_NOTICES.md), lightly trimmed. The functions below them handle the
//! text lines of a page: words with `$...$` math in between.
//!
//! Ported from Paigares 0.3 (`crates/paigares-server/src/cleanup.rs`, itself a port of
//! `server/cleanup.py`). 0.3 kept Python's idea of white space (`str.isspace()`, which also
//! counts the separators U+001C to U+001F) to stay string-for-string equal with the Python
//! server; here white space is Unicode White_Space, as `char::is_whitespace` and the `regex`
//! crate's `\s` have it. Python's `re` has look-around and back-references, the `regex` crate
//! has neither: those few patterns are matched by hand, each next to the pattern it stands for.

use std::sync::LazyLock;

use paigares_model::RegionKind;
use regex::{Captures, Regex};

/// White space inside a character class.
const S: &str = r"\s";

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

/// Whether the text starts with a Unicode letter.
fn starts_with_letter(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_alphabetic)
}

/// `t.strip(" .").upper() == "NONE"`
fn is_none_word(t: &str) -> bool {
    t.trim_matches([' ', '.']).to_uppercase() == "NONE"
}

// ------------------------------------------------------------------ from Mathboard (MIT)
const MATRIX_ENVS: [&str; 6] = [
    "matrix", "pmatrix", "bmatrix", "vmatrix", "Bmatrix", "Vmatrix",
];
const CELL_FIX: [(&str, &str); 7] = [
    ("(", "1"),
    (")", "1"),
    ("|", "1"),
    (r"\bigcirc", "0"),
    (r"\circ", "0"),
    ("o", "0"),
    ("O", "0"),
];

/// The opening half of Python's MATRIX_RE, `(\\begin\{([pbvBV]?matrix)\})(.*?)(\\end\{\2\})`; the
/// back-reference is the search for the matching \end in matrix_matches.
static BEGIN_MATRIX: LazyLock<Regex> = LazyLock::new(|| re(r"\\begin\{([pbvBV]?matrix)\}"));
/// EMPTY_MATRIX_RE, `\\begin\{([pbvBV]?matrix)\}[\s&\\]*\\end\{\1\}`, spelt out per environment.
static EMPTY_MATRIX: LazyLock<Regex> = LazyLock::new(|| {
    let alts: Vec<String> = MATRIX_ENVS
        .iter()
        .map(|e| format!(r"\\begin\{{{e}\}}[{S}&\\]*\\end\{{{e}\}}"))
        .collect();
    re(&alts.join("|"))
});
static LONE_CELL: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?s)^\\begin\{matrix\}(.*)\\end\{matrix\}$"));
static TEXT_DASH: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"\\(?:text|mathrm)\{{[{S}]*(?:-{{1,3}}|\x{{2013}}|\x{{2014}})[{S}]*\}}"
    ))
});
/// TEXT_NONE_RE; Python only ever uses it with fullmatch, hence the anchors.
static TEXT_NONE: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)^\\(?:text|mathrm|textbf|texttt)\{{[{S}]*NONE[{S}]*\.?[{S}]*\}}$"
    ))
});
/// SHORT_MATRIX_RE without its look-behind `(?<![A-Za-z{])`, which short_matrix_matches checks.
static SHORT_MATRIX: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"\\?([pbvBV]?matrix)[{S}]*\{{")));
static NEST: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\begin\{[^}]*\}|\\end\{[^}]*\}|\\[{}&=\\]|[{}]|\n|&|="));
static THINK: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<think>.*?</think>"));
static FENCE_OPEN: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^```[A-Za-z]*[{S}]*")));
static FENCE_CLOSE: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"[{S}]*```$")));
static LATEX_LABEL: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"^(latex|LaTeX)[{S}]*:[{S}]*")));
/// The start of `\\begin\{(equation\*?|displaymath|math)\}(.*)\\end\{\1\}`; clean_latex checks the end.
static DISPLAY_ENV: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\\begin\{(equation\*?|displaymath|math)\}"));
static BEGIN_END_SPACE: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"\\(begin|end)[{S}]+\{{")));
static TRAILING_BREAK: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"\\\\[{S}]*$")));

/// FILLER_RE.sub("", s) for FILLER_RE =
/// `\\(?:[,;:! ]|quad|qquad|displaystyle|textstyle|text|mathrm|boxed)(?![A-Za-z])|[{}\s~&]`.
/// A word only counts when no letter follows, so it has to be the whole run of letters after the
/// backslash: `\textbf` stays, `\text{` goes.
fn strip_filler(s: &str) -> String {
    const WORDS: [&str; 7] = [
        "quad",
        "qquad",
        "displaystyle",
        "textstyle",
        "text",
        "mathrm",
        "boxed",
    ];
    let chars: Vec<char> = s.chars().collect();
    let letter_at = |k: usize| chars.get(k).is_some_and(char::is_ascii_alphabetic);
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            if chars.get(i + 1).is_some_and(|n| ",;:! ".contains(*n)) && !letter_at(i + 2) {
                i += 2;
                continue;
            }
            let run = chars[i + 1..]
                .iter()
                .take_while(|x| x.is_ascii_alphabetic())
                .count();
            let word: String = chars[i + 1..i + 1 + run].iter().collect();
            if WORDS.contains(&word.as_str()) {
                i += 1 + run;
                continue;
            }
        } else if "{}~&".contains(c) || c.is_whitespace() {
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// One match of MATRIX_RE: byte ranges of the whole match, the \begin{...} and the body.
struct MatrixMatch {
    start: usize,
    open_end: usize,
    body_end: usize,
    end: usize,
}

/// MATRIX_RE.finditer: each \begin{env} up to the first \end{env} of the same name after it.
fn matrix_matches(t: &str) -> Vec<MatrixMatch> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(c) = BEGIN_MATRIX.captures_at(t, pos) {
        let open = c.get(0).expect("group 0");
        let close = format!("\\end{{{}}}", &c[1]);
        match t[open.end()..].find(&close) {
            Some(k) => {
                let body_end = open.end() + k;
                out.push(MatrixMatch {
                    start: open.start(),
                    open_end: open.end(),
                    body_end,
                    end: body_end + close.len(),
                });
                pos = body_end + close.len();
            }
            // no \end for it: the search goes on after this \begin, as in Python
            None => pos = open.end(),
        }
    }
    out
}

/// SHORT_MATRIX_RE.finditer -> (start, end, environment). The look-behind (no letter or `{` right
/// before) is checked here; where it fails, Python tries again one character later.
fn short_matrix_matches(t: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(c) = SHORT_MATRIX.captures_at(t, pos) {
        let m = c.get(0).expect("group 0");
        let before = t[..m.start()].chars().next_back();
        if before.is_some_and(|b| b.is_ascii_alphabetic() || b == '{') {
            pos = m.start() + t[m.start()..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        out.push((m.start(), m.end(), c[1].to_string()));
        pos = m.end();
    }
    out
}

fn expand_short_matrices(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    for (start, end, env) in short_matrix_matches(t) {
        if start < i {
            continue;
        }
        let (mut depth, mut j) = (1i32, end);
        while j < t.len() && depth != 0 {
            if b[j] == b'\\' {
                // the backslash and the character after it (Python: j += 2)
                j += 1;
                j += t[j..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            depth += match b[j] {
                b'{' => 1,
                b'}' => -1,
                _ => 0,
            };
            j += t[j..].chars().next().map_or(1, char::len_utf8);
        }
        if depth != 0 {
            break;
        }
        out.push_str(&t[i..start]);
        out.push_str(&format!(
            "\\begin{{{env}}} {} \\end{{{env}}}",
            str::trim(&t[end..j - 1])
        ));
        i = j;
    }
    out + &t[i..]
}

fn fix_matrix_cells(open: &str, body: &str, close: &str) -> String {
    // A bar in every row at the same place between two columns is the line of an augmented matrix;
    // any other lone bar is a 1.
    let cells: Vec<Vec<&str>> = body
        .split("\\\\")
        .filter(|row| !str::trim(row).is_empty())
        .map(|row| row.split('&').map(str::trim).collect())
        .collect();
    let rules = |k: usize| {
        cells.len() > 1
            && k > 0
            && cells
                .iter()
                .all(|row| k + 1 < row.len() && row.get(k) == Some(&"|"))
    };
    let rows: Vec<String> = body
        .split("\\\\")
        .map(|row| {
            let cells: Vec<String> = row
                .split('&')
                .enumerate()
                .map(|(k, c)| {
                    let s = str::trim(c);
                    match CELL_FIX.iter().find(|(fix, _)| *fix == s) {
                        Some(_) if rules(k) => c.to_string(),
                        Some((_, v)) => c.replace(s, v),
                        None => c.to_string(),
                    }
                })
                .collect();
            cells.join("&")
        })
        .collect();
    format!("{open}{}{close}", rows.join("\\\\"))
}

/// MATRIX_RE.sub(_fix_matrix_cells, t)
fn fix_matrices(t: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for m in matrix_matches(t) {
        out.push_str(&t[last..m.start]);
        out.push_str(&fix_matrix_cells(
            &t[m.start..m.open_end],
            &t[m.open_end..m.body_end],
            &t[m.body_end..m.end],
        ));
        last = m.end;
    }
    out + &t[last..]
}

/// Positions of `ch` (a newline, & or =) outside braces and environments.
fn top_level(t: &str, ch: &str) -> Vec<usize> {
    let mut depth = 0i32;
    let mut out = Vec::new();
    for m in NEST.find_iter(t) {
        let s = m.as_str();
        if s == "{" || s.starts_with("\\begin") {
            depth += 1;
        } else if s == "}" || s.starts_with("\\end") {
            depth -= 1;
        } else if s == ch && depth <= 0 {
            out.push(m.start());
        }
    }
    out
}

/// Raw newlines between written lines: stack them (aligned at = when every line has one).
fn stack_lines(t: &str) -> String {
    let cuts = top_level(t, "\n");
    if cuts.is_empty() {
        return t.to_string();
    }
    let starts = std::iter::once(0).chain(cuts.iter().map(|c| c + 1));
    let ends = cuts.iter().copied().chain(std::iter::once(t.len()));
    let lines: Vec<String> = starts
        .zip(ends)
        .map(|(a, b)| str::trim(&TRAILING_BREAK.replace_all(str::trim(&t[a..b]), "")).to_string())
        .filter(|ln| !ln.is_empty())
        .collect();
    if lines.len() < 2 {
        return lines.join(" ");
    }
    let eqs: Vec<Vec<usize>> = lines.iter().map(|ln| top_level(ln, "=")).collect();
    if lines.iter().any(|ln| !top_level(ln, "&").is_empty()) {
        return format!(
            "\\begin{{aligned}} {} \\end{{aligned}}",
            lines.join(" \\\\ ")
        );
    }
    if eqs.iter().all(|e| !e.is_empty()) {
        let rows: Vec<String> = lines
            .iter()
            .zip(&eqs)
            .map(|(ln, e)| format!("{} &{}", str::trim_end(&ln[..e[0]]), &ln[e[0]..]))
            .collect();
        return format!(
            "\\begin{{aligned}} {} \\end{{aligned}}",
            rows.join(" \\\\ ")
        );
    }
    format!(
        "\\begin{{gathered}} {} \\end{{gathered}}",
        lines.join(" \\\\ ")
    )
}

/// Strip the wrappers models like to add; return "" for "nothing to transcribe".
pub fn clean_latex(text: &str) -> String {
    let t = THINK.replace_all(text, "");
    let t = FENCE_OPEN.replace_all(str::trim(&t), "").into_owned();
    let t = FENCE_CLOSE.replace_all(&t, "");
    let mut t = LATEX_LABEL.replace_all(str::trim(&t), "").into_owned();
    for (a, b) in [("$$", "$$"), ("\\[", "\\]"), ("\\(", "\\)"), ("$", "$")] {
        if !(t.starts_with(a) && t.ends_with(b)) {
            continue;
        }
        // t[len(a):-len(b)], which is empty when the two overlap
        let inner = if a.len() + b.len() <= t.len() {
            &t[a.len()..t.len() - b.len()]
        } else {
            ""
        };
        if !str::trim(inner).is_empty() && !inner.contains(a) && !inner.contains(b) {
            t = str::trim(inner).to_string();
            break;
        }
    }
    if let Some(c) = DISPLAY_ENV.captures(&t) {
        let close = format!("\\end{{{}}}", &c[1]);
        let open_end = c.get(0).expect("group 0").end();
        if t.ends_with(&close) && t.len() - close.len() >= open_end {
            t = str::trim(&t[open_end..t.len() - close.len()]).to_string();
        }
    }
    if is_none_word(&t) || TEXT_NONE.is_match(str::trim(&t)) {
        return String::new();
    }
    let t = BEGIN_END_SPACE.replace_all(&t, r"\${1}{");
    let mut t = fix_matrices(&expand_short_matrices(&t));
    if EMPTY_MATRIX.is_match(&t)
        || matrix_matches(&t)
            .iter()
            .any(|m| strip_filler(&t[m.open_end..m.body_end].replace("\\\\", "")).is_empty())
    {
        return String::new();
    }
    if let Some(c) = LONE_CELL.captures(str::trim(&t)) {
        let inner = &c[1];
        if !inner.contains("\\end{matrix}")
            && top_level(inner, "&").is_empty()
            && top_level(inner, "\\\\").is_empty()
        {
            t = str::trim(inner).to_string();
        }
    }
    let t = TEXT_DASH.replace_all(&stack_lines(&t), "-").into_owned();
    if strip_filler(&t.replace("\\\\", "")).is_empty() {
        String::new()
    } else {
        t
    }
}

/// Uni-MuMER writes CROHME-style spaced tokens (x ^ { 2 }); make them read like hand-typed LaTeX.
pub fn tidy_spacing(text: &str) -> String {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"(?s)\\[A-Za-z]+|\\.|[{S}]+|.")));
    static COMMAND: LazyLock<Regex> = LazyLock::new(|| re(r"^\\[A-Za-z]+$"));
    static SPACES: LazyLock<Regex> = LazyLock::new(|| re(r" {2,}"));
    let mut out: Vec<String> = Vec::new();
    for m in TOKEN.find_iter(str::trim(text)) {
        let tok = m.as_str();
        if tok.chars().all(char::is_whitespace) {
            continue;
        }
        if out.last().is_some_and(|l| COMMAND.is_match(l)) && starts_with_letter(tok) {
            out.push(" ".into());
        }
        out.push(if tok == "&" || tok == "\\\\" {
            format!(" {tok} ")
        } else {
            tok.to_string()
        });
    }
    str::trim(&SPACES.replace_all(&out.concat(), " ")).to_string()
}

// ------------------------------------------------------------------ Paigares: text with $math$

/// Split at $...$ (\( \), \[ \] and $$ $$ count too) into (is_math, text); \$ stays text.
pub fn segments(t: &str) -> Vec<(bool, String)> {
    static PAREN: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\\\((.*?)\\\)"));
    static BRACKET: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\\\[(.*?)\\\]"));
    static DOUBLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\$\$(.*?)\$\$"));
    let dollars = |c: &Captures| format!("${}$", &c[1]);
    let t = PAREN.replace_all(t, dollars);
    let t = BRACKET.replace_all(&t, dollars);
    let t = DOUBLE.replace_all(&t, dollars);
    let chars: Vec<char> = t.chars().collect();
    let (mut out, mut buf, mut math, mut i) = (Vec::new(), String::new(), false, 0);
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            buf.push(c);
            buf.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '$' {
            if !buf.is_empty() {
                out.push((math, std::mem::take(&mut buf)));
            }
            math = !math;
        } else {
            buf.push(c);
        }
        i += 1;
    }
    if !buf.is_empty() {
        out.push((math, buf));
    }
    out
}

/// The formula when a reading is nothing but one $...$ (trailing punctuation allowed), else None.
pub fn math_only(t: &str) -> Option<String> {
    static TRAILING: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"[.,;][{S}]*$")));
    let segs = segments(&TRAILING.replace_all(str::trim(t), ""));
    match segs.as_slice() {
        [(true, s)] if !str::trim(s).is_empty() => Some(str::trim(s).to_string()),
        _ => None,
    }
}

/// Whether a reply to a line of text has a formula with nothing in it (`$ $`, `$$`, `$\quad$`).
pub fn has_empty_formula(t: &str) -> bool {
    static DOUBLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\$\$(.*?)\$\$"));
    // what is left of `$$` once whole `$$...$$` are gone is an empty `$...$`
    DOUBLE.replace_all(&t.replace("\\$", ""), "").contains("$$")
        || segments(t)
            .iter()
            .any(|(math, s)| *math && strip_filler(s).is_empty())
}

static LATEX_HINT: LazyLock<Regex> = LazyLock::new(|| re(r"\\[A-Za-z]+|[\^_]\{|[\^_][A-Za-z0-9]"));
// what a model may put before its reading, in English or (for German notes) in German
static PREAMBLE: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)^(?:transcription|transkription|output|text|answer|antwort|latex)[{S}]*:[{S}]*"
    ))
});
/// OPERATOR, only ever used with fullmatch.
static OPERATOR: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:[=<>+\-*/|≤≥≠→⇒∈]+|\\[A-Za-z]+)$"));

/// REPEAT = `(.{3,40}?)\1{4,}$`, searched: a piece of 3 to 40 characters and four or more copies of
/// it up to the end. -> (byte offset where it starts, the piece). Like Python: the earliest start
/// wins, then the shortest piece; `$` also matches before a newline that ends the text.
fn find_repeat(t: &str) -> Option<(usize, String)> {
    let chars: Vec<char> = t.chars().collect();
    let offsets: Vec<usize> = t.char_indices().map(|(b, _)| b).collect();
    let n = chars.len();
    let mut ends = vec![n];
    if chars.last() == Some(&'\n') {
        ends.push(n - 1);
    }
    for i in 0..n {
        for len in 3..=40 {
            if i + len > n {
                break;
            }
            let piece = &chars[i..i + len];
            let repeats_to = |e: usize| {
                e >= i + 5 * len
                    && (e - i).is_multiple_of(len)
                    && (i + len..e)
                        .step_by(len)
                        .all(|p| &chars[p..p + len] == piece)
            };
            if ends.iter().any(|&e| repeats_to(e)) {
                return Some((offsets[i], piece.iter().collect()));
            }
        }
    }
    None
}

/// LaTeX written without $ signs: put $ around the words that are math, and the operators between them.
fn dollar_bare_math(t: &str) -> String {
    let toks: Vec<&str> = t.split(' ').collect();
    let mut is_m: Vec<bool> = toks.iter().map(|w| LATEX_HINT.is_match(w)).collect();
    for i in 0..toks.len() {
        // an operator between two math words joins them
        if !is_m[i]
            && OPERATOR.is_match(toks[i])
            && 0 < i
            && i + 1 < toks.len()
            && is_m[i - 1]
            && (is_m[i + 1] || LATEX_HINT.is_match(toks[i + 1]) || toks[i + 1].chars().count() <= 3)
        {
            is_m[i] = true;
            is_m[i + 1] = true;
        }
    }
    let (mut out, mut run): (Vec<String>, Vec<&str>) = (Vec::new(), Vec::new());
    for (w, m) in toks
        .iter()
        .copied()
        .chain([""])
        .zip(is_m.iter().copied().chain([false]))
    {
        if m {
            run.push(w);
            continue;
        }
        if !run.is_empty() {
            out.push(format!("${}$", run.join(" ")));
            run.clear();
        }
        if !w.is_empty() {
            out.push(w.to_string());
        }
    }
    out.join(" ")
}

/// A text-model reading of one line, cell or label -> one line of text with $math$, or "".
/// Code keeps its spacing and gets no `$`; every other kind is read as text with math.
pub fn clean_reading(raw: &str, kind: RegionKind) -> String {
    static SPACES: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"[{S}]{{2,}}")));
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| re(r"^-?\d+(?:[.,]\d+)?$"));
    let t = THINK.replace_all(raw, "");
    let t = FENCE_OPEN.replace_all(str::trim(&t), "").into_owned();
    let t = FENCE_CLOSE.replace_all(&t, "");
    let mut t = PREAMBLE.replace_all(str::trim(&t), "").into_owned();
    if let Some((start, piece)) = find_repeat(&t) {
        // a model stuck in a loop: keep one copy
        t = format!("{}{piece}", &t[..start]);
    }
    if kind == RegionKind::Code {
        return if str::trim(&t).to_uppercase() == "NONE" {
            String::new()
        } else {
            str::trim_end(&t).to_string()
        };
    }
    let q = t.as_bytes().first().copied();
    if t.len() >= 2
        && q == t.as_bytes().last().copied()
        && q.is_some_and(|q| b"\"'`".contains(&q))
        && !t[1..t.len() - 1].contains(q.map_or('"', char::from))
    {
        t = str::trim(&t[1..t.len() - 1]).to_string();
    }
    let mut t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if is_none_word(&t) || TEXT_NONE.is_match(&t) {
        return String::new();
    }
    if !t.contains('$') && !t.contains("\\(") && !t.contains("\\[") && LATEX_HINT.is_match(&t) {
        t = dollar_bare_math(&t);
    }
    let mut out = String::new();
    for (is_math, s) in segments(&t) {
        if is_math {
            let c = clean_latex(&s);
            if !c.is_empty() {
                out.push_str(&format!("${c}$"));
            }
        } else {
            out.push_str(&s);
        }
    }
    let t = str::trim(&SPACES.replace_all(&out, " ")).to_string();
    match math_only(&t) {
        Some(f) if NUMBER.is_match(&f) => f, // $12$ is just 12
        _ => t,
    }
}

// ------------------------------------------------------------------ Paigares: maths signs

/// A Unicode maths sign or Greek letter as the LaTeX command for it. KaTeX and Typst set most of
/// these characters as they are, pdfLaTeX none of them inside a formula, and a formula with a raw
/// sign in it compares unequal to the same formula typed by hand.
fn sign_command(c: char) -> Option<&'static str> {
    Some(match c {
        '∧' => r"\land",
        '∨' => r"\lor",
        '¬' => r"\neg",
        '⊕' => r"\oplus",
        '⊗' => r"\otimes",
        '→' => r"\to",
        '←' => r"\leftarrow",
        '↔' => r"\leftrightarrow",
        '⇒' => r"\Rightarrow",
        '⇐' => r"\Leftarrow",
        '⇔' => r"\Leftrightarrow",
        '↦' => r"\mapsto",
        '≤' => r"\leq",
        '≥' => r"\geq",
        '≠' => r"\neq",
        '≈' => r"\approx",
        '≡' => r"\equiv",
        '∈' => r"\in",
        '∉' => r"\notin",
        '⊂' => r"\subset",
        '⊆' => r"\subseteq",
        '⊃' => r"\supset",
        '⊇' => r"\supseteq",
        '∪' => r"\cup",
        '∩' => r"\cap",
        '∖' => r"\setminus",
        '∅' => r"\emptyset",
        '∀' => r"\forall",
        '∃' => r"\exists",
        '∞' => r"\infty",
        '∑' => r"\sum",
        '∏' => r"\prod",
        '∫' => r"\int",
        '∂' => r"\partial",
        '∇' => r"\nabla",
        '∘' => r"\circ",
        '±' => r"\pm",
        '∓' => r"\mp",
        '·' | '⋅' => r"\cdot",
        '×' => r"\times",
        '÷' => r"\div",
        '⊥' => r"\bot",
        '⊤' => r"\top",
        '⟨' => r"\langle",
        '⟩' => r"\rangle",
        '…' => r"\dots",
        'α' => r"\alpha",
        'β' => r"\beta",
        'γ' => r"\gamma",
        'δ' => r"\delta",
        'ε' => r"\varepsilon",
        'ϵ' => r"\epsilon",
        'ζ' => r"\zeta",
        'η' => r"\eta",
        'θ' => r"\theta",
        'κ' => r"\kappa",
        'λ' => r"\lambda",
        'μ' | 'µ' => r"\mu",
        'ν' => r"\nu",
        'ξ' => r"\xi",
        'π' => r"\pi",
        'ρ' => r"\rho",
        'σ' => r"\sigma",
        'τ' => r"\tau",
        'φ' => r"\varphi",
        'ϕ' => r"\phi",
        'χ' => r"\chi",
        'ψ' => r"\psi",
        'ω' => r"\omega",
        'Γ' => r"\Gamma",
        'Δ' => r"\Delta",
        'Θ' => r"\Theta",
        'Λ' => r"\Lambda",
        'Σ' => r"\Sigma",
        'Π' => r"\Pi",
        'Φ' => r"\Phi",
        'Ψ' => r"\Psi",
        'Ω' => r"\Omega",
        _ => return None,
    })
}

/// Commands whose argument is text, where a maths command would be wrong.
const TEXT_COMMANDS: [&str; 7] = [
    "text", "textbf", "textit", "textrm", "texttt", "textsf", "mbox",
];

/// The command name that starts at `chars[i]` (a backslash): its letters, without the backslash.
fn command_at(chars: &[char], i: usize) -> String {
    chars[i + 1..]
        .iter()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect()
}

/// The index after the `{...}` group that starts at `chars[i]`; `i` when no group starts there
/// or it never closes.
fn group_end(chars: &[char], i: usize) -> usize {
    if chars.get(i) != Some(&'{') {
        return i;
    }
    let mut depth = 0usize;
    let mut k = i;
    while k < chars.len() {
        match chars[k] {
            '\\' => k += 1,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
        k += 1;
    }
    i
}

/// Raw Unicode maths signs in a formula as LaTeX commands (`A ∧ B` -> `A \land B`); what stands
/// in `\text{...}` stays.
fn unicode_to_commands(tex: &str) -> String {
    let chars: Vec<char> = tex.chars().collect();
    let mut out = String::with_capacity(tex.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let name = command_at(&chars, i);
            let mut end = (i + 1 + name.len().max(1)).min(chars.len());
            if TEXT_COMMANDS.contains(&name.as_str()) {
                let open = (end..chars.len())
                    .find(|&k| !chars[k].is_whitespace())
                    .unwrap_or(end);
                end = group_end(&chars, open).max(end);
            }
            out.extend(&chars[i..end]);
            i = end;
            continue;
        }
        match sign_command(c) {
            Some(cmd) => {
                out.push_str(cmd);
                if chars.get(i + 1).is_some_and(char::is_ascii_alphabetic) {
                    out.push(' ');
                }
            }
            None => out.push(c),
        }
        i += 1;
    }
    out
}

/// `\sum` where only the letter makes sense: no limits, and then a relation, a set operation, a
/// comma, a closing bracket, a Kleene star (raised or not) or plus, or nothing at all
/// (`\sum = \{0, 1\}`, `(Q, \sum, \delta)`, `w \in \sum^*`). The models read the capital sigma
/// of an alphabet as the sum sign. A sum has limits or a summand after it and stays.
fn sum_to_sigma(tex: &str) -> String {
    const AFTER: [&str; 22] = [
        "subseteq",
        "subset",
        "supseteq",
        "supset",
        "neq",
        "ne",
        "equiv",
        "in",
        "notin",
        "ni",
        "times",
        "cup",
        "cap",
        "setminus",
        "backslash",
        "to",
        "rightarrow",
        "mapsto",
        "right",
        "rangle",
        "rbrace",
        "mid",
    ];
    let chars: Vec<char> = tex.chars().collect();
    let mut out = String::with_capacity(tex.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let name = command_at(&chars, i);
        let end = (i + 1 + name.len().max(1)).min(chars.len());
        if name != "sum" {
            out.extend(&chars[i..end]);
            i = end;
            continue;
        }
        let rest: String = chars[end..].iter().collect();
        let rest = rest.trim_start();
        let letter = match rest.chars().next() {
            None => true,
            Some('=' | ',' | ';' | ')' | ']' | '}' | '$' | '*') => true,
            Some(':') => rest.starts_with(":="),
            Some('^') => {
                let script = rest[1..].trim_start();
                ["*", "+", "{*}", "{+}", r"\ast", r"{\ast}"]
                    .iter()
                    .any(|s| script.starts_with(s))
            }
            Some('\\') => {
                let next: Vec<char> = rest.chars().collect();
                let word = command_at(&next, 0);
                AFTER.contains(&word.as_str()) || rest.starts_with(r"\}")
            }
            Some(_) => false,
        };
        out.push_str(if letter { r"\Sigma" } else { r"\sum" });
        i = end;
    }
    out
}

/// Commands after which a group stands for itself: relations and set operations take no argument.
const BEFORE_SET: [&str; 27] = [
    "in",
    "notin",
    "ni",
    "subseteq",
    "subset",
    "supseteq",
    "supset",
    "neq",
    "ne",
    "equiv",
    "cup",
    "cap",
    "setminus",
    "backslash",
    "times",
    "to",
    "rightarrow",
    "mapsto",
    "coloneqq",
    "land",
    "lor",
    "wedge",
    "vee",
    "Rightarrow",
    "Leftrightarrow",
    "iff",
    "implies",
];

/// Commands that style or split the group they stand in, so the group is no set.
const IN_GROUP: [&str; 15] = [
    "over",
    "atop",
    "above",
    "choose",
    "brace",
    "brack",
    "rm",
    "bf",
    "it",
    "sf",
    "tt",
    "cal",
    "displaystyle",
    "textstyle",
    "scriptstyle",
];

/// What stands before a group.
#[derive(Clone, Copy, PartialEq)]
enum Before {
    /// A relation, a set operation, or the brace or comma of a set: a group here is a set.
    Relation,
    /// The start of the formula, a bracket, a comma: a group here is a set when it lists or
    /// describes something.
    Open,
    /// A command, a script sign, a letter: the group is an argument.
    Argument,
}

/// Whether the group `chars[open..end]` can be a set by what is in it.
fn holds_a_set(chars: &[char], open: usize, end: usize, before: Before) -> bool {
    let inner = &chars[open + 1..end - 1];
    let (mut depth, mut content, mut lists) = (0i32, false, false);
    let last = inner.iter().rposition(|c| !c.is_whitespace());
    let mut i = 0;
    while i < inner.len() {
        match inner[i] {
            '\\' => {
                let name = command_at(inner, i);
                if IN_GROUP.contains(&name.as_str()) {
                    return false;
                }
                content |= !name.is_empty();
                lists |= depth == 0 && ["mid", "ldots", "dots"].contains(&name.as_str());
                i += name.len().max(1);
            }
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            // `|x|` is a value, `x | x > 0` a condition; a comma alone is a decimal one (`{,}`).
            ',' | '|' if depth == 0 => lists |= content && Some(i) != last,
            c => content |= c.is_alphanumeric(),
        }
        i += 1;
    }
    let script = chars[end..].iter().find(|c| !c.is_whitespace());
    content && (lists || before == Before::Relation && !matches!(script, Some('^' | '_')))
}

/// The braces of a set, which LaTeX draws only with a backslash: the model reads
/// `L = \{a^n b^n | n \geq 0\}` and writes `L = {a^n b^n | n \geq 0}` now and then, and the set
/// came out without its braces. A group that is an argument (`\frac{a}{b}`, `x^{1, 2}`) stays.
fn draw_set_braces(tex: &str) -> String {
    let chars: Vec<char> = tex.chars().collect();
    let mut out = String::with_capacity(tex.len());
    // Whether each brace that is open belongs to a set.
    let mut sets: Vec<bool> = Vec::new();
    let mut before = Before::Open;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let mut end = i + 1;
        match c {
            '\\' => {
                let name = command_at(&chars, i);
                end = (i + 1 + name.len().max(1)).min(chars.len());
                if TEXT_COMMANDS.contains(&name.as_str()) {
                    end = group_end(&chars, end).max(end);
                }
                match chars.get(i + 1) {
                    Some('{') => before = Before::Relation,
                    Some(' ' | ',' | ';' | ':' | '!') => {}
                    _ if BEFORE_SET.contains(&name.as_str()) => before = Before::Relation,
                    _ => before = Before::Argument,
                }
            }
            '{' => {
                let close = group_end(&chars, i);
                let set = close > i
                    && before != Before::Argument
                    && holds_a_set(&chars, i, close, before);
                if set {
                    out.push('\\');
                }
                sets.push(set);
                before = if set {
                    Before::Relation
                } else {
                    Before::Argument
                };
            }
            '}' => {
                if sets.pop() == Some(true) {
                    out.push('\\');
                }
                before = Before::Argument;
            }
            '=' => before = Before::Relation,
            ',' if sets.last() == Some(&true) => before = Before::Relation,
            '(' | '[' | ',' | ';' | ':' | '|' => before = Before::Open,
            c if c.is_whitespace() => {}
            _ => before = Before::Argument,
        }
        out.extend(&chars[i..end]);
        i = end;
    }
    out
}

/// A cleaned reading with its formulas in plain LaTeX commands: raw Unicode maths signs become
/// commands, a `\sum` that can only be the letter becomes `\Sigma`, and the braces of a set are
/// drawn. In a line of text only what stands between `$` is a formula; the reading of a formula
/// region is one all through, with or without `$`. Code stays as it is.
pub fn plain_commands(reading: &str, kind: RegionKind) -> String {
    let formula = |tex: &str| draw_set_braces(&sum_to_sigma(&unicode_to_commands(tex)));
    match kind {
        RegionKind::Code => reading.to_owned(),
        RegionKind::Math if !reading.contains('$') => formula(reading),
        _ => {
            let mut out = String::with_capacity(reading.len());
            for (is_math, s) in segments(reading) {
                if is_math {
                    out.push('$');
                    out.push_str(&formula(&s));
                    out.push('$');
                } else {
                    out.push_str(&s);
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line of an augmented matrix, read as a cell of its own, had become a column of ones: a
    /// wrong matrix the reader was sure of. A bar anywhere else is still a 1.
    #[test]
    fn the_line_of_an_augmented_matrix_is_no_column_of_ones() {
        let line = r"\begin{pmatrix} 1 & 2 & | & 5 \\ 3 & 4 & | & 6 \end{pmatrix}";
        assert_eq!(clean_latex(line), line);
        for (raw, want) in [
            // At the edge, in one row of two, in a single row.
            (
                r"\begin{pmatrix} | & 2 \\ | & 3 \end{pmatrix}",
                r"\begin{pmatrix} 1 & 2 \\ 1 & 3 \end{pmatrix}",
            ),
            (
                r"\begin{pmatrix} 1 & | & 5 \\ 3 & 4 & 6 \end{pmatrix}",
                r"\begin{pmatrix} 1 & 1 & 5 \\ 3 & 4 & 6 \end{pmatrix}",
            ),
            (
                r"\begin{pmatrix} 1 & | & 5 \end{pmatrix}",
                r"\begin{pmatrix} 1 & 1 & 5 \end{pmatrix}",
            ),
        ] {
            assert_eq!(clean_latex(raw), want);
        }
    }

    /// A model read the alphabet's capital sigma as a sum sign (`\Sigma = \{0, 1\}` came back as
    /// `\sum = \{0,1\}`) and wrote operators as raw Unicode (`A ∧ 1 = A`).
    #[test]
    fn a_sum_sign_without_a_sum_is_the_letter() {
        for (raw, want) in [
            (r"\sum = \{0,1\}", r"\Sigma = \{0,1\}"),
            (
                r"M = (Q, \sum, \delta, q_0, F)",
                r"M = (Q, \Sigma, \delta, q_0, F)",
            ),
            (r"w \in \sum^*", r"w \in \Sigma^*"),
            (r"w \in \sum^{*}", r"w \in \Sigma^{*}"),
            (r"L(G) \subseteq \sum^+", r"L(G) \subseteq \Sigma^+"),
            (
                r"\delta: Q \times \sum \to Q",
                r"\delta: Q \times \Sigma \to Q",
            ),
            (
                r"\overline{L} = \sum^* \setminus L",
                r"\overline{L} = \Sigma^* \setminus L",
            ),
            (r"a \in \sum", r"a \in \Sigma"),
            (r"L(G) \subseteq \sum*", r"L(G) \subseteq \Sigma*"),
            (r"T = \sum * \backslash L", r"T = \Sigma * \backslash L"),
            (r"f(\sum)", r"f(\Sigma)"),
            (r"\{a, b\} \subseteq \sum\}", r"\{a, b\} \subseteq \Sigma\}"),
        ] {
            assert_eq!(plain_commands(raw, RegionKind::Math), want, "{raw}");
        }
    }

    #[test]
    fn a_sum_stays_a_sum() {
        for raw in [
            r"\sum_{i=1}^{n} a_i b_i",
            r"\sum_{i=1}^n i = \frac{n(n+1)}{2}",
            r"\sum_i x_i = 1",
            r"\sum^{n}_{i=0} 2^i",
            r"\sum^n a_n",
            r"C_0 = -I_0 + \sum_{t=1}^{n} \frac{E_t - A_t}{(1+i)^t}",
            r"\sum a_i",
            r"\sum\limits_{k} k",
            r"\sum (x_i - \bar{x})^2",
            r"\sum |a_n| < \infty",
            r"\summe = 1",
        ] {
            assert_eq!(plain_commands(raw, RegionKind::Math), raw, "{raw}");
        }
    }

    #[test]
    fn unicode_maths_signs_become_commands() {
        for (raw, want) in [
            ("A ∧ 1 = A", r"A \land 1 = A"),
            ("A∧B ∨ ¬C", r"A\land B \lor \neg C"),
            ("f: Q × Σ → Q", r"f: Q \times \Sigma \to Q"),
            ("w ∈ Σ^*", r"w \in \Sigma^*"),
            (
                "∀n ≥ n_0: f(n) ≤ c · g(n)",
                r"\forall n \geq n_0: f(n) \leq c \cdot g(n)",
            ),
            ("Σ = \\{0, 1\\}", r"\Sigma = \{0, 1\}"),
            ("∑ = \\{0, 1\\}", r"\Sigma = \{0, 1\}"),
            ("∑_{i=1}^{n} a_i", r"\sum_{i=1}^{n} a_i"),
            ("x \\text{ für α ≤ 1}", "x \\text{ für α ≤ 1}"),
            (r"\alpha \leq \beta", r"\alpha \leq \beta"),
        ] {
            assert_eq!(plain_commands(raw, RegionKind::Math), want, "{raw}");
        }
    }

    /// `L = {a^n b^n | n >= 0}` came out without the braces of the set (issue 99).
    #[test]
    fn a_set_keeps_its_braces() {
        for (raw, want) in [
            (r"L = {a^n b^n | n \geq 0}", r"L = \{a^n b^n | n \geq 0\}"),
            (r"{a^n | n \geq 0}", r"\{a^n | n \geq 0\}"),
            (r"\Sigma = {0, 1}", r"\Sigma = \{0, 1\}"),
            (r"w \in {a,b}^*", r"w \in \{a,b\}^*"),
            (r"F = {q_2}", r"F = \{q_2\}"),
            (
                r"M = ({q_0, q_1}, \Sigma, \delta, q_0, {q_1, q_2})",
                r"M = (\{q_0, q_1\}, \Sigma, \delta, q_0, \{q_1, q_2\})",
            ),
            (
                r"P = { {a}, {a, b}, \emptyset }",
                r"P = \{ \{a\}, \{a, b\}, \emptyset \}",
            ),
            (
                r"A \cup {x_{1,2}} \setminus {1, \ldots, n}",
                r"A \cup \{x_{1,2}\} \setminus \{1, \ldots, n\}",
            ),
            (
                r"A = {x \in \mathbb{R} \mid x^{2} < 2}",
                r"A = \{x \in \mathbb{R} \mid x^{2} < 2\}",
            ),
        ] {
            assert_eq!(plain_commands(raw, RegionKind::Math), want, "{raw}");
        }
        for same in [
            r"L = \{a^n b^n | n \geq 0\}",
            r"\frac{a, b}{c, d}",
            r"x_{1, 2}^{a | b}",
            r"\overline{A, B} = \sqrt[3]{x, y}",
            r"\overline {A, B}",
            r"3{,}14 + {}^{14}C",
            r"{ \cal L } = {n \choose k}",
            r"= {\rm rang} A",
            r"{|x|} + {f(x, y)}",
            r"= {\Sigma}^*",
            r"\text{= {a, b}}",
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
            r"x = {a, b",
        ] {
            assert_eq!(plain_commands(same, RegionKind::Math), same);
        }
        assert_eq!(
            plain_commands("L = ${a^n b^n | n ≥ 0}$ {x, y}", RegionKind::Line),
            r"L = $\{a^n b^n | n \geq 0\}$ {x, y}",
            "in a line of text only the formula changes"
        );
    }

    #[test]
    fn only_the_formulas_of_a_text_line_change() {
        assert_eq!(
            plain_commands(
                "Für alle x ∈ M gilt $x ∈ Σ^*$ und Σ ist endlich.",
                RegionKind::Line
            ),
            r"Für alle x ∈ M gilt $x \in \Sigma^*$ und Σ ist endlich."
        );
        assert_eq!(
            plain_commands(r"Preis: 5 \$ und $\sum = \{a\}$", RegionKind::Line),
            r"Preis: 5 \$ und $\Sigma = \{a\}$"
        );
        assert_eq!(
            plain_commands("$A ∧ B$", RegionKind::Math),
            r"$A \land B$",
            "a formula region's reading keeps its dollars for the core to take off"
        );
        assert_eq!(
            plain_commands("if a ∧ b: Σ = 0", RegionKind::Code),
            "if a ∧ b: Σ = 0"
        );
    }

    /// The kinds of 0.3: only code is cleaned differently.
    fn kind_of(kind: &str) -> RegionKind {
        match kind {
            "code" => RegionKind::Code,
            "label" => RegionKind::Label,
            "line" | "cell" => RegionKind::Line,
            other => panic!("unknown kind {other}"),
        }
    }

    /// CleanupTest.test_readings in tests/test_server.py (slugify is the store's, ported there).
    #[test]
    fn readings() {
        assert_eq!(
            clean_reading("```\nStart state $q_0 \\in Q$\n```", RegionKind::Line),
            "Start state $q_0 \\in Q$"
        );
        assert_eq!(clean_reading("NONE", RegionKind::Line), "");
        assert_eq!(
            clean_reading("\\frac{a}{b}", RegionKind::Line),
            "$\\frac{a}{b}$"
        );
        assert_eq!(
            clean_reading("We have \\delta(q,a) = p for all", RegionKind::Line),
            "We have $\\delta(q,a) = p$ for all"
        );
        assert_eq!(clean_reading("$0$", RegionKind::Line), "0");
        assert_eq!(
            clean_reading("Transcription: \"Hello\"", RegionKind::Line),
            "Hello"
        );
        assert_eq!(
            clean_reading("Transkription: Hallo", RegionKind::Line),
            "Hallo",
            "the German preamble too"
        );
        assert_eq!(
            clean_reading("for (int i = 0; i < n; i++) {", RegionKind::Code),
            "for (int i = 0; i < n; i++) {"
        );
        assert_eq!(math_only("$x^2$.").as_deref(), Some("x^2"));
        assert_eq!(math_only("a $x$"), None);
        assert_eq!(segments("a \\$ b"), vec![(false, "a \\$ b".to_string())]);
    }

    /// The hand-written stand-ins for look-around and back-references, against Python's results.
    #[test]
    fn hand_matched_patterns() {
        // FILLER_RE: a word counts only when no letter follows
        assert_eq!(
            strip_filler("\\quad x \\, y \\,z \\textbf{a} \\text{b}\\qquadx"),
            "xy\\,z\\textbfab\\qquadx"
        );
        assert_eq!(
            strip_filler("\\displaystyle\\textstyle\\boxed{}\\mathrm{} ~&\u{3000}"),
            ""
        );
        // SHORT_MATRIX_RE's look-behind: after a letter it starts one character later
        assert_eq!(
            expand_short_matrices("a\\pmatrix{1 & 2}"),
            "a\\\\begin{pmatrix} 1 & 2 \\end{pmatrix}"
        );
        assert_eq!(expand_short_matrices("xpmatrix{1}"), "xpmatrix{1}");
        assert_eq!(expand_short_matrices("{matrix{1}}"), "{matrix{1}}");
        assert_eq!(
            expand_short_matrices("bmatrix {a \\} b} c"),
            "\\begin{bmatrix} a \\} b \\end{bmatrix} c"
        );
        assert_eq!(
            expand_short_matrices("pmatrix{1 pmatrix{2"),
            "pmatrix{1 pmatrix{2"
        );
        // REPEAT: earliest start, then the shortest piece; ends at the end (or before a final newline)
        assert_eq!(find_repeat("ab abcabcabcabcabc"), Some((3, "abc".into())));
        assert_eq!(find_repeat("xyzxyzxyzxyzxyz\n"), Some((0, "xyz".into())));
        assert_eq!(find_repeat("xyzxyzxyzxyz"), None);
        assert_eq!(find_repeat("ääbääbääbääbääb"), Some((0, "ääb".into())));
        // MATRIX_RE's back-reference: the \end of the same name
        let t = "\\begin{pmatrix} a \\end{bmatrix} \\end{pmatrix}";
        let m = &matrix_matches(t)[0];
        assert_eq!(
            (&t[m.open_end..m.body_end], m.end),
            (" a \\end{bmatrix} ", t.len())
        );
    }

    /// Readings that go through every branch, with what server/cleanup.py made of them
    /// (`python3 -c 'from server import cleanup; print(repr(cleanup.clean_reading(raw, kind)))'`).
    #[test]
    fn readings_like_python() {
        for (raw, kind, want) in READINGS {
            assert_eq!(
                clean_reading(raw, kind_of(kind)),
                *want,
                "clean_reading({raw:?}, {kind:?})"
            );
        }
    }

    #[test]
    fn latex_like_python() {
        for (raw, want) in LATEX {
            assert_eq!(clean_latex(raw), *want, "clean_latex({raw:?})");
        }
        for (raw, want) in SPACING {
            assert_eq!(tidy_spacing(raw), *want, "tidy_spacing({raw:?})");
        }
        for (raw, want) in MATH_ONLY {
            assert_eq!(math_only(raw).as_deref(), *want, "math_only({raw:?})");
        }
    }

    // ---- inputs and what server/cleanup.py (Python 3.13) returned for them
    const READINGS: &[(&str, &str, &str)] = &[
        ("<think>hmm</think>  $x$ and $y$", "line", "$x$ and $y$"),
        (
            "```latex\n\\alpha + \\beta\n```",
            "line",
            "$\\alpha + \\beta$",
        ),
        ("Output: $a_1, a_2$.", "line", "$a_1, a_2$."),
        ("ANSWER : 'q_0'", "label", "$q_0$"),
        ("\\text{NONE.}", "cell", ""),
        ("none .", "line", ""),
        ("`x`", "cell", "x"),
        ("\"a \"b\" c\"", "line", "\"a \"b\" c\""),
        ("la la la la la la la ", "line", "la la"),
        ("abcabcabcabcabcabc", "line", "abc"),
        (
            "Die Menge $\\{1,2,3\\}$ ist endlich",
            "line",
            "Die Menge $\\{1,2,3\\}$ ist endlich",
        ),
        (
            "Sei \\(x \\in A\\) und \\[y\\]",
            "line",
            "Sei $x \\in A$ und $y$",
        ),
        ("$$\\sum_{i=1}^n i$$", "line", "$\\sum_{i=1}^n i$"),
        ("$12$", "cell", "12"),
        ("$-3,5$.", "cell", "-3,5"),
        ("Preis: 5 \\$ pro Stück", "line", "Preis: 5 \\$ pro Stück"),
        ("x^2 + y^2 = z^2", "line", "$x^2 + y^2 = z^2$"),
        ("a \\to b \\to c", "label", "a $\\to$ b $\\to$ c"),
        ("f(x) = x_1 + 3 und g", "line", "f(x) = $x_1 + 3$ und g"),
        ("a_1 < a_2 <= a_3", "line", "$a_1 < a_2 <= a_3$"),
        (
            "Es gilt x = 5 und \\lambda",
            "line",
            "Es gilt x = 5 und $\\lambda$",
        ),
        (
            "$pmatrix{1 & 0 \\\\ 0 & 1}$",
            "line",
            "$\\begin{pmatrix} 1 & 0 \\\\ 0 & 1 \\end{pmatrix}$",
        ),
        (
            "$\\begin{pmatrix} ( & o \\\\ | & O \\end{pmatrix}$",
            "line",
            "$\\begin{pmatrix} 1 & 0 \\\\ 1 & 0 \\end{pmatrix}$",
        ),
        (
            "$\\begin{bmatrix} \\quad & \\, \\end{bmatrix}$ rest",
            "line",
            "rest",
        ),
        ("$\\begin{matrix} x+1 \\end{matrix}$", "cell", "$x+1$"),
        (
            "$\\begin {pmatrix} a \\end {pmatrix}$",
            "line",
            "$\\begin{pmatrix} a \\end{pmatrix}$",
        ),
        ("$\\text{--}$ und $\\mathrm{ — }$", "line", "$-$ und $-$"),
        (
            "Übergänge  zwischen\tZuständen",
            "line",
            "Übergänge zwischen Zuständen",
        ),
        ("x\u{3000}y\tz\u{a0}w", "line", "x y z w"),
        ("$x$$y$", "line", "$x$$y$"),
        ("```\nprint('hi')\n```", "code", "print('hi')"),
        ("NONE", "code", ""),
        ("  x = 1  \n", "code", "x = 1"),
        (
            "for i in range(3): for i in range(3): for i in range(3): for i in range(3): for i in range(3):",
            "code",
            "for i in range(3): for i in range(3): for i in range(3): for i in range(3): for i in range(3):",
        ),
        (
            "Sei $q_0$ der Startzustand, $F \\subseteq Q$.",
            "line",
            "Sei $q_0$ der Startzustand, $F \\subseteq Q$.",
        ),
        ("$\\boxed{}$ leer", "line", "leer"),
        ("Antwort: $\\frac{1}{2}$", "line", "$\\frac{1}{2}$"),
        ("\\alpha", "label", "$\\alpha$"),
        ("q0 -> q1", "label", "q0 -> q1"),
        ("<think>\nlong\nthought</think>NONE", "line", ""),
        ("'", "line", "'"),
        ("\"\"", "line", ""),
        ("text: $\\mathrm{NONE}$", "cell", ""),
        ("$x_{1}$ und $x^{2}$", "line", "$x_{1}$ und $x^{2}$"),
        ("LaTeX: \\int_0^1 f(x) dx", "line", "$\\int_0^1$ f(x) dx"),
        ("$a$ = $b$", "line", "$a$ = $b$"),
        ("$ x $", "cell", "$x$"),
        ("$7$.", "cell", "7"),
        ("$a\\\\b$", "line", "$a\\\\b$"),
        ("Hallo$", "line", "Hallo"),
        ("\\$5 \\(", "line", "\\$5 \\("),
        ("x ≤ y → z_1", "line", "x ≤ y → $z_1$"),
        ("haha haha haha haha haha haha", "line", "haha haha"),
    ];
    const LATEX: &[(&str, &str)] = &[
        (
            "<think>x</think>```latex\n\\frac{a}{b}\n```",
            "\\frac{a}{b}",
        ),
        ("$$x^2$$", "x^2"),
        ("\\[x\\]", "x"),
        ("\\(a\\) + \\(b\\)", "\\(a\\) + \\(b\\)"),
        ("$a$ $b$", "$a$ $b$"),
        ("\\begin{equation*} E = mc^2 \\end{equation*}", "E = mc^2"),
        (
            "\\begin{equation} a \\end{math}",
            "\\begin{equation} a \\end{math}",
        ),
        ("\\begin{displaymath}\\end{displaymath}", ""),
        ("LaTeX: x+y", "x+y"),
        ("latex : \\sqrt{2}", "\\sqrt{2}"),
        (
            "a = b\nc = d",
            "\\begin{aligned} a &= b \\\\ c &= d \\end{aligned}",
        ),
        ("a = b\nc", "\\begin{gathered} a = b \\\\ c \\end{gathered}"),
        ("a & b\nc", "\\begin{aligned} a & b \\\\ c \\end{aligned}"),
        (
            "x \\\\\ny \\\\",
            "\\begin{gathered} x \\\\ y \\end{gathered}",
        ),
        ("a\n\nb", "\\begin{gathered} a \\\\ b \\end{gathered}"),
        ("a\n  \n", "a"),
        (
            "\\begin{cases} a\nb \\end{cases}",
            "\\begin{cases} a\nb \\end{cases}",
        ),
        ("{a\nb}", "{a\nb}"),
        (
            "x = 1 \\\\\n  = 2",
            "\\begin{aligned} x &= 1 \\\\  &= 2 \\end{aligned}",
        ),
        (
            "pmatrix{1 & 2 \\\\ 3 & 4}",
            "\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}",
        ),
        ("Bmatrix{o & O}", "\\begin{Bmatrix} 0 & 0 \\end{Bmatrix}"),
        ("vmatrix{}", ""),
        ("\\begin{matrix} \\end{matrix}", ""),
        (
            "\\begin{matrix} a & b \\end{matrix}",
            "\\begin{matrix} a & b \\end{matrix}",
        ),
        ("\\begin{matrix} \\circ \\end{matrix}", "0"),
        (
            "\\begin{matrix} a \\\\ b \\end{matrix}",
            "\\begin{matrix} a \\\\ b \\end{matrix}",
        ),
        ("\\text{ – }", "-"),
        ("\\mathrm{---}", "-"),
        ("\\quad", ""),
        ("\\,x", "\\,x"),
        ("NONE.", ""),
        ("\\textbf{ none }", ""),
        ("\\TEXT{None}", ""),
        ("x \\\\ y", "x \\\\ y"),
        ("a\\pmatrix{1}", "a\\\\begin{pmatrix} 1 \\end{pmatrix}"),
        (
            "matrix{x} + bmatrix{y}",
            "\\begin{matrix} x \\end{matrix} + \\begin{bmatrix} y \\end{bmatrix}",
        ),
        ("pmatrix{a", "pmatrix{a"),
        (
            "\\begin{pmatrix}a\\end{pmatrix}\\begin{pmatrix}\\end{pmatrix}",
            "",
        ),
        ("x\u{3000}=\u{3000}y\n", "x\u{3000}=\u{3000}y"),
        ("```\n```", ""),
        ("$", "$"),
        ("$$", "$$"),
        ("\\(\\)", "\\(\\)"),
        ("{}", ""),
        (
            "\\begin{matrix}\\begin{matrix} x \\end{matrix}\\end{matrix}",
            "\\begin{matrix}\\begin{matrix} x \\end{matrix}\\end{matrix}",
        ),
    ];
    const SPACING: &[(&str, &str)] = &[
        ("x ^ { 2 }", "x^{2}"),
        ("\\frac { a } { b }", "\\frac{a}{b}"),
        ("\\alpha x", "\\alpha x"),
        ("\\alpha \\beta", "\\alpha\\beta"),
        ("a & b \\\\ c & d", "a & b \\\\ c & d"),
        ("\\sum _ { i = 1 } ^ { n } i", "\\sum_{i=1}^{n}i"),
        ("\\mathrm { d } x", "\\mathrm{d}x"),
        ("\\cdot ä", "\\cdot ä"),
        ("\\cdot 1", "\\cdot1"),
        ("\\ \\ x", "\\ \\ x"),
        ("  \t q _ 0  ", "q_0"),
        ("\\left ( x \\right )", "\\left(x\\right)"),
        ("a\u{a0}b", "ab"),
        ("\\", "\\"),
        ("x \\\n y", "x\\\ny"),
    ];
    const MATH_ONLY: &[(&str, Option<&str>)] = &[
        ("$x^2$.", Some("x^2")),
        ("$x$, ", Some("x")),
        ("$ $", None),
        ("a $x$", None),
        ("\\(x\\);", Some("x")),
        ("$$y$$", Some("y")),
        ("$x$ $y$", None),
        ("$x$;\n", Some("x")),
        ("$x$..", None),
        ("$\\$$", Some("\\$")),
    ];
}
