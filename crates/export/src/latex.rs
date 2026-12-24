//! The LaTeX project (plan, "Export": `main.tex`, one file per lecture, only the packages in use;
//! compiles on Overleaf with pdfLaTeX and LuaLaTeX, without `fontspec`, `minted` or shell
//! escape; architecture §9).
//!
//! Everything Paigares writes into a `.tex` file passes a gate first: text from readings,
//! titles and names through [`escape_text`], which never lets a character become a command;
//! formulas only when [`math_safe`] holds (the converter parses them, and nothing in them reads
//! or writes files, defines macros or changes catcodes), otherwise the block goes in as a figure
//! of its ink, like every unchecked reading.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use paigares_model::BlockType;
use paigares_model::ast::{Block, Content, Inline};

use crate::arrange::{self, Group, Placed, Set, arrange, body, groups, steps};
use crate::assemble::exported;
use crate::bundle::{Bundle, Words};
use crate::study::plain;
use crate::{conv, ink, picture};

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
            // A shorthand of babel's ngerman ("a is ä): always the plain quote mark.
            '"' => out.push_str(r"\textquotedbl{}"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Unicode characters pdfLaTeX does not set in text, as the maths that does (0.3 `latex.js`).
fn math_char(c: char) -> Option<&'static str> {
    Some(match c {
        '→' => r"\rightarrow",
        '⇒' => r"\Rightarrow",
        '⇔' => r"\Leftrightarrow",
        '←' => r"\leftarrow",
        '↔' => r"\leftrightarrow",
        '⟹' => r"\Longrightarrow",
        '⟺' => r"\Longleftrightarrow",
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
        '∅' => r"\emptyset",
        '∀' => r"\forall",
        '∃' => r"\exists",
        '∞' => r"\infty",
        '∑' => r"\sum",
        '∏' => r"\prod",
        '∫' => r"\int",
        '√' => r"\surd",
        '∂' => r"\partial",
        '∇' => r"\nabla",
        '¬' => r"\neg",
        '∧' => r"\land",
        '∨' => r"\lor",
        '⊕' => r"\oplus",
        '⊗' => r"\otimes",
        '∘' => r"\circ",
        '±' => r"\pm",
        '∓' => r"\mp",
        '·' => r"\cdot",
        'α' => r"\alpha",
        'β' => r"\beta",
        'γ' => r"\gamma",
        'δ' => r"\delta",
        'ε' => r"\varepsilon",
        'ζ' => r"\zeta",
        'ϵ' => r"\epsilon",
        'η' => r"\eta",
        'θ' => r"\theta",
        'ϑ' => r"\vartheta",
        'ι' => r"\iota",
        'κ' => r"\kappa",
        'λ' => r"\lambda",
        'μ' => r"\mu",
        'ν' => r"\nu",
        'ξ' => r"\xi",
        'π' => r"\pi",
        'ϖ' => r"\varpi",
        'ρ' => r"\rho",
        'ϱ' => r"\varrho",
        'σ' => r"\sigma",
        'ς' => r"\varsigma",
        'τ' => r"\tau",
        'υ' => r"\upsilon",
        'φ' => r"\varphi",
        'ϕ' => r"\phi",
        'χ' => r"\chi",
        'ψ' => r"\psi",
        'ω' => r"\omega",
        'Γ' => r"\Gamma",
        'Δ' => r"\Delta",
        'Θ' => r"\Theta",
        'Λ' => r"\Lambda",
        'Ξ' => r"\Xi",
        'Σ' => r"\Sigma",
        'Π' => r"\Pi",
        'Υ' => r"\Upsilon",
        'Φ' => r"\Phi",
        'Ψ' => r"\Psi",
        'Ω' => r"\Omega",
        'ℕ' => r"\mathbb{N}",
        'ℤ' => r"\mathbb{Z}",
        'ℚ' => r"\mathbb{Q}",
        'ℝ' => r"\mathbb{R}",
        'ℂ' => r"\mathbb{C}",
        '⊥' => r"\bot",
        '⊤' => r"\top",
        '⟨' => r"\langle",
        '⟩' => r"\rangle",
        '⌊' => r"\lfloor",
        '⌋' => r"\rfloor",
        '⌈' => r"\lceil",
        '⌉' => r"\rceil",
        '⊢' => r"\vdash",
        '⊨' => r"\models",
        '∥' => r"\parallel",
        '∠' => r"\angle",
        '⋯' => r"\cdots",
        '∖' => r"\setminus",
        '⋅' => r"\cdot",
        '⇐' => r"\Leftarrow",
        '∣' => r"\mid",
        '≪' => r"\ll",
        '≫' => r"\gg",
        '∝' => r"\propto",
        '∼' => r"\sim",
        '≅' => r"\cong",
        'ℓ' => r"\ell",
        _ => return None,
    })
}

/// Text for pdfLaTeX and LuaLaTeX with T1 and UTF-8: [`escape_text`], maths symbols as inline
/// maths, and anything neither sets as a question mark (never a command).
pub fn text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii() {
            out.push_str(&escape_text(&chars[i].to_string()));
            i += 1;
        } else if let Some(used) = beyond_ascii(&chars[i..], (r"\(", r"\)"), &mut out) {
            i += used;
        } else {
            out.push('?');
            i += 1;
        }
    }
    out
}

/// Sets the character beyond ASCII that `chars` begins with, in text, and says how many
/// characters that took; `None` when neither engine sets it. `(open, close)` begin and end maths.
fn beyond_ascii(chars: &[char], (open, close): (&str, &str), out: &mut String) -> Option<usize> {
    let c = *chars.first()?;
    if let Some(cmd) = math_char(c) {
        let _ = write!(out, "{open}{cmd}{close}");
    } else if c == '−' {
        let _ = write!(out, "{open}-{close}");
    } else if ('\u{a0}'..='\u{ff}').contains(&c) || "–—„“”‚‘’…€".contains(c) {
        out.push(c);
    } else {
        // A run of lowered or raised characters (the reader writes `(255)₁₀` in a line it
        // takes for text) is one index or one exponent.
        let (raised, _) = script_char(c)?;
        let run: String = chars
            .iter()
            .map_while(|&k| script_char(k).filter(|(r, _)| *r == raised))
            .map(|(_, k)| k)
            .collect();
        let sign = if raised { '^' } else { '_' };
        let _ = write!(out, "{open}{sign}{{{run}}}{close}");
        return Some(run.chars().count());
    }
    Some(1)
}

/// What stands in a formula's `\text{...}`: commands and signs of ASCII as they are, the rest as
/// [`text`] sets it, and maths between dollar signs as [`math`] does. `None` when a character is
/// left that neither engine sets.
fn text_in_math(chars: &[char]) -> Option<String> {
    let mut out = String::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                let end = (i + 2).min(chars.len());
                out.extend(&chars[i..end]);
                i = end;
            }
            '$' => {
                let mut end = i + 1;
                while end < chars.len() && chars[end] != '$' {
                    end += if chars[end] == '\\' { 2 } else { 1 };
                }
                let inner: String = chars.get(i + 1..end)?.iter().collect();
                let _ = write!(out, "${}$", math(&inner)?);
                i = end + 1;
            }
            c if c.is_ascii() => {
                out.push(c);
                i += 1;
            }
            _ => i += beyond_ascii(&chars[i..], ("$", "$"), &mut out)?,
        }
    }
    Some(out)
}

/// Commands whose argument is text: what stands in it is set as text, not as maths.
const TEXT_ARGUMENT: &[&str] = &[
    "text",
    "textbf",
    "textit",
    "textrm",
    "textsf",
    "texttt",
    "textnormal",
    "mbox",
];

/// Characters text sets in its own way and a formula needs a command for; all of them from the
/// LaTeX kernel.
fn math_only_char(c: char) -> Option<&'static str> {
    Some(match c {
        '×' => r"\times",
        '÷' => r"\div",
        '…' => r"\dots",
        '−' => "-",
        '°' => r"^{\circ}",
        '′' => "'",
        _ => return None,
    })
}

/// A subscript or superscript character of Unicode as what it stands for: `true` for a
/// superscript.
fn script_char(c: char) -> Option<(bool, char)> {
    const SUB: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₒₓₕₖₗₘₙₚₛₜᵢⱼ";
    const SUB_AS: &str = "0123456789+-=()aeoxhklmnpstij";
    const SUP: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ";
    const SUP_AS: &str = "0123456789+-=()ni";
    let at = |set: &str, to: &str| {
        let i = set.chars().position(|k| k == c)?;
        to.chars().nth(i)
    };
    at(SUB, SUB_AS)
        .map(|k| (false, k))
        .or_else(|| at(SUP, SUP_AS).map(|k| (true, k)))
}

/// A formula for pdfLaTeX and LuaLaTeX: the Unicode maths signs, Greek letters and raised or
/// lowered digits in it as the commands that set them ([`math_char`]), so a correction typed
/// with `∧`, `≤` or `x₁₀` compiles; KaTeX and Typst set those characters as they are, pdfLaTeX
/// stops at them. What stands in `\text{...}` stays text ([`text_in_math`]). `None` when a character is left that
/// neither engine sets in maths (the block then goes in as ink).
pub fn math(tex: &str) -> Option<String> {
    let chars: Vec<char> = tex.chars().collect();
    let mut out = String::with_capacity(tex.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let len = chars[i + 1..]
                .iter()
                .take_while(|k| k.is_ascii_alphabetic())
                .count();
            let name: String = chars[i + 1..i + 1 + len].iter().collect();
            let mut end = (i + 1 + len.max(1)).min(chars.len());
            if TEXT_ARGUMENT.contains(&name.as_str()) {
                // The argument in braces.
                let open = (end..chars.len()).find(|&k| !chars[k].is_whitespace());
                if let Some(open) = open.filter(|&k| chars[k] == '{') {
                    let mut depth = 0usize;
                    let mut k = open;
                    while k < chars.len() {
                        match chars[k] {
                            '\\' => k += 1,
                            '{' => depth += 1,
                            '}' => depth = depth.saturating_sub(1),
                            _ => {}
                        }
                        k += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    end = k.min(chars.len());
                    out.extend(&chars[i..=open]);
                    out.push_str(&text_in_math(&chars[open + 1..end])?);
                    i = end;
                    continue;
                }
            }
            out.extend(&chars[i..end]);
            i = end;
            continue;
        }
        if let Some((raised, _)) = script_char(c) {
            // A run of them is one exponent or one index.
            let mut run = String::new();
            while let Some((r, k)) = chars.get(i).copied().and_then(script_char) {
                if r != raised {
                    break;
                }
                run.push(k);
                i += 1;
            }
            let _ = write!(out, "{}{{{run}}}", if raised { '^' } else { '_' });
            continue;
        }
        if let Some(cmd) = math_char(c).or_else(|| math_only_char(c)) {
            out.push_str(cmd);
            if cmd.ends_with(|k: char| k.is_ascii_alphabetic())
                && chars.get(i + 1).is_some_and(char::is_ascii_alphabetic)
            {
                out.push(' ');
            }
        } else if c.is_ascii() {
            out.push(c);
        } else {
            return None;
        }
        i += 1;
    }
    Some(out)
}

/// Whether a command of [`math_char`] comes from amssymb. All its others are in the LaTeX kernel
/// (`the_symbols_of_text_need_no_more_than_the_project_loads` holds them to that).
fn needs_amssymb(cmd: &str) -> bool {
    cmd.starts_with(r"\mathbb")
}

/// [`text`] for the project: notes when a symbol in it needs a package.
fn set_text(s: &str, needs: &mut Needs) -> String {
    needs.math |= s.chars().filter_map(math_char).any(needs_amssymb);
    text(s)
}

/// Control words a formula never holds in the project: they read or write files, define or
/// change macros, catcodes or the job. KaTeX accepts some of them; LaTeX would run them.
const FORBIDDEN: &[&str] = &[
    "input",
    "include",
    "InputIfFileExists",
    "write",
    "immediate",
    "openout",
    "openin",
    "read",
    "readline",
    "closein",
    "closeout",
    "def",
    "edef",
    "gdef",
    "xdef",
    "let",
    "futurelet",
    "newcommand",
    "renewcommand",
    "providecommand",
    "DeclareRobustCommand",
    "newenvironment",
    "renewenvironment",
    "csname",
    "endcsname",
    "expandafter",
    "catcode",
    "lccode",
    "uccode",
    "mathcode",
    "sfcode",
    "delcode",
    "special",
    "directlua",
    "luaexec",
    "latelua",
    "usepackage",
    "RequirePackage",
    "documentclass",
    "makeatletter",
    "makeatother",
    "scantokens",
    "everyeof",
    "everypar",
    "everymath",
    "everydisplay",
    "jobname",
    "endinput",
    "afterassignment",
    "aftergroup",
    "uppercase",
    "lowercase",
    "verb",
    "url",
    "href",
    "includegraphics",
    "pdfprimitive",
    "pdfliteral",
    "message",
    "errmessage",
    "show",
    "showthe",
    "end",
    "begingroup",
    "endgroup",
    "loop",
    "repeat",
    "relax",
    "noexpand",
    "detokenize",
    "unexpanded",
    "string",
    "the",
    "number",
    "romannumeral",
    "char",
    "chardef",
    "mathchardef",
    "countdef",
    "dimendef",
    "toksdef",
    "newcount",
    "newtoks",
    "global",
    "outer",
    "long",
    "protected",
    "tracingall",
    "batchmode",
    "nonstopmode",
    "scrollmode",
    "errorstopmode",
    "shipout",
    "output",
    // KaTeX-only, or meaning something else in LaTeX: the formula goes in as ink.
    "htmlClass",
    "htmlId",
    "htmlStyle",
    "htmlData",
    "or",
    "and",
];

/// Commands of the converter's own grammar (`conv`) that the project lets through: every other
/// control word of a formula must be a symbol or operator the converter knows, or one of
/// [`DEFINITIONS`] or the package commands. Macro definitions, links, files, labels, `\relax` and
/// `\char` are left out on purpose.
const COMMANDS: &[&str] = &[
    "AA",
    "AE",
    "Alpha",
    "Bbb",
    "Beta",
    "Big",
    "Bmatrix",
    "Bra",
    "Braket",
    "C",
    "Complex",
    "Epsilon",
    "Eta",
    "H",
    "Iota",
    "KaTeX",
    "Kappa",
    "Ket",
    "LARGE",
    "LaTeX",
    "Large",
    "Mu",
    "N",
    "Nu",
    "O",
    "OE",
    "Omicron",
    "Overrightarrow",
    "P",
    "Q",
    "R",
    "Reals",
    "Rho",
    "S",
    "Set",
    "Tau",
    "TeX",
    "Vert",
    "Vmatrix",
    "Z",
    "Zeta",
    "aa",
    "above",
    "acute",
    "ae",
    "allowbreak",
    "angl",
    "angln",
    "array",
    "atop",
    "backslash",
    "bar",
    "bcancel",
    "begin",
    "bf",
    "bfseries",
    "big",
    "bigg",
    "binom",
    "bm",
    "bmatrix",
    "bmod",
    "bold",
    "boldsymbol",
    "boxed",
    "bra",
    "brace",
    "braket",
    "breve",
    "c",
    "cal",
    "cancel",
    "cases",
    "cfrac",
    "check",
    "choose",
    "circledR",
    "clap",
    "colon",
    "color",
    "colorbox",
    "copyright",
    "cr",
    "dag",
    "darray",
    "dbinom",
    "dcases",
    "ddag",
    "ddddot",
    "dddot",
    "ddot",
    "degree",
    "dfrac",
    "displaystyle",
    "dot",
    "dots",
    "drcases",
    "emph",
    "end",
    "enspace",
    "ensuremath",
    "fbox",
    "fcolorbox",
    "footnotesize",
    "frac",
    "frak",
    "genfrac",
    "grave",
    "hat",
    "hbox",
    "hphantom",
    "hskip",
    "hspace",
    "huge",
    "i",
    "intop",
    "it",
    "itshape",
    "j",
    "kern",
    "ket",
    "l",
    "lVert",
    "large",
    "lbrace",
    "ldots",
    "left",
    "llap",
    "lvert",
    "maltese",
    "mathbb",
    "mathbf",
    "mathbin",
    "mathcal",
    "mathchoice",
    "mathclap",
    "mathclose",
    "mathfrak",
    "mathinner",
    "mathit",
    "mathllap",
    "mathnormal",
    "mathop",
    "mathopen",
    "mathord",
    "mathpunct",
    "mathreflectbox",
    "mathrel",
    "mathring",
    "mathrlap",
    "mathrm",
    "mathscr",
    "mathsf",
    "mathsfit",
    "mathstrut",
    "mathtt",
    "mbox",
    "medspace",
    "middle",
    "mkern",
    "mod",
    "mskip",
    "mspace",
    "natnums",
    "negmedspace",
    "negthickspace",
    "negthinspace",
    "newline",
    "nobreak",
    "nobreakspace",
    "normalsize",
    "not",
    "o",
    "oe",
    "operatorname",
    "over",
    "overbrace",
    "overbracket",
    "overgroup",
    "overleftarrow",
    "overleftharpoon",
    "overleftrightarrow",
    "overline",
    "overlinesegment",
    "overrightarrow",
    "overrightharpoon",
    "overset",
    "phantom",
    "phase",
    "pmatrix",
    "pmb",
    "pmod",
    "pod",
    "pounds",
    "qquad",
    "quad",
    "r",
    "rVert",
    "raisebox",
    "rbrace",
    "rcases",
    "reals",
    "reflectbox",
    "right",
    "rlap",
    "rm",
    "rule",
    "rvert",
    "scriptscriptstyle",
    "scriptsize",
    "scriptstyle",
    "set",
    "sf",
    "sffamily",
    "sl",
    "small",
    "smash",
    "sout",
    "space",
    "sqrt",
    "ss",
    "stackrel",
    "strut",
    "subarray",
    "substack",
    "tag",
    "tbinom",
    "text",
    "textasciicircum",
    "textasciitilde",
    "textbackslash",
    "textbar",
    "textbf",
    "textbullet",
    "textcolor",
    "textcopyright",
    "textdagger",
    "textdaggerdbl",
    "textdegree",
    "textdollar",
    "textellipsis",
    "textemdash",
    "textendash",
    "textgreater",
    "textit",
    "textless",
    "textmd",
    "textnormal",
    "textparagraph",
    "textquotedblleft",
    "textquotedblright",
    "textquoteleft",
    "textquoteright",
    "textregistered",
    "textrm",
    "textsection",
    "textsf",
    "textsfmath",
    "textsl",
    "textsterling",
    "textstyle",
    "texttt",
    "textunderscore",
    "textup",
    "tfrac",
    "thickspace",
    "thinspace",
    "tilde",
    "tiny",
    "tt",
    "ttfamily",
    "u",
    "underbar",
    "underbrace",
    "underbracket",
    "undergroup",
    "underleftarrow",
    "underleftrightarrow",
    "underline",
    "underlinesegment",
    "underrightarrow",
    "underset",
    "utilde",
    "v",
    "vcenter",
    "vec",
    "vert",
    "vmatrix",
    "vphantom",
    "widecheck",
    "widehat",
    "widetilde",
    "xLeftarrow",
    "xLeftrightarrow",
    "xRightarrow",
    "xcancel",
    "xhookleftarrow",
    "xhookrightarrow",
    "xleftarrow",
    "xleftequilibrium",
    "xleftharpoondown",
    "xleftharpoonup",
    "xleftrightarrow",
    "xleftrightharpoons",
    "xlongequal",
    "xmapsto",
    "xrightarrow",
    "xrightequilibrium",
    "xrightharpoondown",
    "xrightharpoonup",
    "xrightleftharpoons",
    "xtwoheadleftarrow",
    "xtwoheadrightarrow",
];

/// Environments a formula may open: the ones amsmath has.
const ENVIRONMENTS: &[&str] = &[
    "matrix",
    "pmatrix",
    "bmatrix",
    "Bmatrix",
    "vmatrix",
    "Vmatrix",
    "smallmatrix",
    "cases",
    "aligned",
    "alignedat",
    "gathered",
    "split",
    "array",
    "subarray",
    "align",
    "align*",
    "gather",
    "gather*",
    "equation",
    "equation*",
    "alignat",
    "alignat*",
    "multline",
    "multline*",
];

/// Environments that stand on their own in display maths: written without `\[ \]`.
const TOP_LEVEL: &[&str] = &[
    "align",
    "align*",
    "gather",
    "gather*",
    "equation",
    "equation*",
    "alignat",
    "alignat*",
    "multline",
    "multline*",
];

/// The control words of a formula and the names its `\begin` and `\end` take.
fn control_words(tex: &str) -> (Vec<&str>, Vec<&str>) {
    let bytes = tex.as_bytes();
    let (mut words, mut envs) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
            end += 1;
        }
        if end == start {
            i = start + 1;
            continue;
        }
        let word = &tex[start..end];
        if word == "begin" || word == "end" {
            let rest = tex[end..].trim_start();
            if let Some(body) = rest.strip_prefix('{') {
                envs.push(body.split('}').next().unwrap_or(""));
            }
        } else {
            words.push(word);
        }
        i = end;
    }
    (words, envs)
}

/// Whether a formula goes into the project as LaTeX: the converter parses it (so it is in the
/// subset KaTeX accepts), and it holds no forbidden control word, no `^^` character code, no
/// comment, no `\begin` or `\end` of an environment amsmath lacks, and no line break that could
/// end a paragraph.
pub fn math_safe(tex: &str) -> bool {
    // No control character but line breaks and tabs: TeX reads some of them as `^` (character
    // codes) or as the end of a paragraph.
    if tex.contains("^^")
        || tex
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return false;
    }
    // Arguments the converter passes on unread: inserted material in array columns.
    if ["@{", "!{", ">{", "<{", "\\@"]
        .iter()
        .any(|p| tex.contains(p))
    {
        return false;
    }
    // A quote is a babel shorthand, a lone `#` a macro parameter.
    let b = tex.as_bytes();
    if b.iter()
        .enumerate()
        .any(|(i, &c)| (c == b'"' || c == b'#') && (i == 0 || b[i - 1] != b'\\'))
    {
        return false;
    }
    // A line of nothing but spaces ends the paragraph, inside maths too.
    if tex.trim().split('\n').any(|line| line.trim().is_empty()) && tex.trim().contains('\n') {
        return false;
    }
    // An unescaped `%` would comment out what follows it, the closing delimiter included.
    let mut escaped = false;
    for c in tex.chars() {
        if c == '%' && !escaped {
            return false;
        }
        escaped = c == '\\' && !escaped;
    }
    let (words, envs) = control_words(tex);
    if words.iter().any(|w| FORBIDDEN.contains(w) || !allowed(w)) {
        return false;
    }
    if envs.iter().any(|e| !ENVIRONMENTS.contains(e)) {
        return false;
    }
    // align, equation and the like stand only on their own, as the whole formula.
    if envs.iter().any(|e| TOP_LEVEL.contains(e)) && !own_environment(tex) {
        return false;
    }
    conv::convert(tex, true).is_ok()
}

/// Commands KaTeX knows and LaTeX with amsmath and amssymb does not, with their definition (the
/// arguments and body of `\providecommand`). Packages TeX Live installs only in full (braket,
/// stmaryrd) are replaced by definitions, so the project compiles on a small TeX too.
const DEFINITIONS: &[(&str, &str)] = &[
    ("N", r"{\mathbb{N}}"),
    ("Z", r"{\mathbb{Z}}"),
    ("Q", r"{\mathbb{Q}}"),
    ("R", r"{\mathbb{R}}"),
    ("C", r"{\mathbb{C}}"),
    ("Reals", r"{\mathbb{R}}"),
    ("reals", r"{\mathbb{R}}"),
    ("Complex", r"{\mathbb{C}}"),
    ("cnums", r"{\mathbb{C}}"),
    ("natnums", r"{\mathbb{N}}"),
    ("Bbb", r"{\mathbb}"),
    ("bold", r"{\mathbf}"),
    ("argmax", r"{\operatorname*{arg\,max}}"),
    ("argmin", r"{\operatorname*{arg\,min}}"),
    ("lang", r"{\langle}"),
    ("rang", r"{\rangle}"),
    ("larr", r"{\leftarrow}"),
    ("rarr", r"{\rightarrow}"),
    ("uarr", r"{\uparrow}"),
    ("darr", r"{\downarrow}"),
    ("harr", r"{\leftrightarrow}"),
    ("lrarr", r"{\leftrightarrow}"),
    ("Larr", r"{\Leftarrow}"),
    ("Rarr", r"{\Rightarrow}"),
    ("Uarr", r"{\Uparrow}"),
    ("Darr", r"{\Downarrow}"),
    ("Harr", r"{\Leftrightarrow}"),
    ("Lrarr", r"{\Leftrightarrow}"),
    ("lArr", r"{\Leftarrow}"),
    ("rArr", r"{\Rightarrow}"),
    ("hArr", r"{\Leftrightarrow}"),
    ("infin", r"{\infty}"),
    ("isin", r"{\in}"),
    ("exist", r"{\exists}"),
    ("real", r"{\Re}"),
    ("image", r"{\Im}"),
    ("alef", r"{\aleph}"),
    ("alefsym", r"{\aleph}"),
    ("plusmn", r"{\pm}"),
    ("sub", r"{\subset}"),
    ("sube", r"{\subseteq}"),
    ("supe", r"{\supseteq}"),
    ("bull", r"{\bullet}"),
    ("sdot", r"{\cdot}"),
    ("weierp", r"{\wp}"),
    ("braket", r"[1]{\langle #1 \rangle}"),
    ("Braket", r"[1]{\left\langle #1 \right\rangle}"),
    ("bra", r"[1]{\langle #1 \rvert}"),
    ("Bra", r"[1]{\left\langle #1 \right\rvert}"),
    ("ket", r"[1]{\lvert #1 \rangle}"),
    ("Ket", r"[1]{\left\lvert #1 \right\rangle}"),
    ("set", r"[1]{\{ #1 \}}"),
    ("Set", r"[1]{\left\{ #1 \right\}}"),
    ("llbracket", r"{[\![}"),
    ("rrbracket", r"{]\!]}"),
];

/// Packages and definitions a formula needs beyond amsmath and amssymb.
fn math_packages(tex: &str, needs: &mut Needs) {
    let (words, _) = control_words(tex);
    for w in words {
        if let Some((name, _)) = DEFINITIONS.iter().find(|(n, _)| *n == w) {
            needs.defines.insert(name);
            continue;
        }
        let packages = &mut needs.packages;
        match w {
            "bm" | "boldsymbol" => {
                packages.insert("bm");
            }
            "coloneqq" | "Coloneqq" | "eqqcolon" | "Eqqcolon" | "coloneq" | "Coloneq"
            | "eqcolon" | "Eqcolon" | "vcentcolon" | "dblcolon" | "mathclap" | "mathllap"
            | "mathrlap" | "dcases" | "rcases" => {
                packages.insert("mathtools");
            }

            "cancel" | "bcancel" | "xcancel" | "cancelto" => {
                packages.insert("cancel");
            }
            "color" | "textcolor" | "colorbox" | "fcolorbox" => {
                packages.insert("xcolor");
            }
            "mathscr" => {
                packages.insert("mathrsfs");
            }
            _ => {}
        }
    }
}

/// Whether a control word may stand in a formula of the project.
fn allowed(word: &str) -> bool {
    COMMANDS.contains(&word)
        || conv::known_symbol(word)
        || DEFINITIONS.iter().any(|(n, _)| *n == word)
        || matches!(
            word,
            "coloneqq"
                | "Coloneqq"
                | "eqqcolon"
                | "Eqqcolon"
                | "coloneq"
                | "Coloneq"
                | "eqcolon"
                | "Eqcolon"
                | "vcentcolon"
                | "dblcolon"
                | "mathclap"
                | "mathllap"
                | "mathrlap"
                | "dcases"
                | "rcases"
                | "bm"
                | "boldsymbol"
                | "cancel"
                | "bcancel"
                | "xcancel"
                | "cancelto"
                | "color"
                | "textcolor"
                | "colorbox"
                | "fcolorbox"
                | "mathscr"
                | "sin"
                | "cos"
                | "lim"
        )
}

/// Whether the formula is one environment of [`TOP_LEVEL`] and nothing else.
fn own_environment(tex: &str) -> bool {
    let t = tex.trim();
    let Some(env) = t
        .strip_prefix(r"\begin{")
        .and_then(|r| r.split('}').next())
        .filter(|env| TOP_LEVEL.contains(env))
    else {
        return false;
    };
    let (open, close) = (format!(r"\begin{{{env}}}"), format!(r"\end{{{env}}}"));
    t.ends_with(&close) && t.matches(&open).count() == 1 && t.matches(&close).count() == 1
}

/// A display formula: on its own lines, in `\[ \]` unless it is an environment of its own.
fn display(tex: &str) -> String {
    let t = tex.trim();
    if own_environment(t) {
        format!("{t}\n")
    } else {
        format!("\\[\n{t}\n\\]\n")
    }
}

/// The LaTeX of an environment's name, or `None` for a block that is not one.
fn environment(t: BlockType) -> Option<&'static str> {
    Some(match t {
        BlockType::Definition => "definition",
        BlockType::Theorem => "theorem",
        BlockType::Lemma => "lemma",
        BlockType::Proof => "proof",
        BlockType::Example => "example",
        BlockType::Remark => "remark",
        _ => return None,
    })
}

/// The project written from a bundle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Project {
    /// The files, `main.tex` first.
    pub files: Vec<(String, Vec<u8>)>,
    /// Blocks that would be typeset but went in as figures of their ink.
    pub as_ink: Vec<usize>,
}

/// What one section needs of the preamble.
#[derive(Default)]
struct Needs {
    math: bool,
    graphics: bool,
    code: bool,
    envs: BTreeSet<&'static str>,
    packages: BTreeSet<&'static str>,
    defines: BTreeSet<&'static str>,
}

/// A formula as LaTeX takes it, `None` when it must not go in.
fn formula(tex: &str, needs: &mut Needs) -> Option<String> {
    let tex = math(tex)?;
    if !math_safe(&tex) {
        return None;
    }
    needs.math = true;
    math_packages(&tex, needs);
    Some(tex.trim().to_owned())
}

/// Code as `lstlisting` takes it: characters it does not know become `?`. `beside` a number its
/// first line stands on the line of `\item`.
fn listing(code: &str, beside: bool) -> String {
    // Nothing but the exact end line ends a listing.
    let code: String = code
        .replace(r"\end{lstlisting}", r"\end {lstlisting}")
        .chars()
        .map(|c| match c {
            '\n' | '\t' | ' '..='~' | 'ä' | 'ö' | 'ü' | 'Ä' | 'Ö' | 'Ü' | 'ß' => c,
            _ => '?',
        })
        .collect();
    let (start, up) = if beside {
        ("\\leavevmode\n", r"[aboveskip=-0.75\baselineskip]")
    } else {
        ("", "")
    };
    format!("{start}\\begin{{lstlisting}}{up}\n{code}\n\\end{{lstlisting}}\n")
}

/// A group of blocks as one piece of text (`crate::arrange`); `None` when a part of it goes in as
/// ink and each block has to be set on its own.
fn together(blocks: &[Placed], group: &Group, needs: &mut Needs) -> Option<String> {
    let members = &blocks[group.members.clone()];
    // In an item formulas start at the left, beside the number or below its text.
    let item = group.label.is_some() || group.inside;
    let beside = |tex: &str| {
        if own_environment(tex) {
            display(tex)
        } else {
            format!(r"\(\displaystyle {tex}\)")
        }
    };
    match &group.set {
        Set::Lines => {
            let mut out = String::new();
            for p in members {
                match body(p) {
                    Content::Math { tex, .. } if item => {
                        out.push_str(&beside(&formula(&tex, needs)?));
                        out.push('\n');
                    }
                    content => out.push_str(&typeset(&p.block, &content, needs)?),
                }
            }
            Some(out)
        }
        Set::Row => {
            let parts: Option<Vec<String>> = members
                .iter()
                .map(|p| match body(p) {
                    Content::Math { tex, .. } => Some(beside(&formula(&tex, needs)?)),
                    c => Some(typeset(&p.block, &c, needs)?.trim_end().to_owned()),
                })
                .collect();
            Some(format!("{}\n", parts?.join(" \\qquad\n")))
        }
        Set::Steps => {
            let rows: Option<Vec<String>> = members
                .iter()
                .map(|p| formula(&arrange::formula(&body(p))?, needs))
                .collect();
            let rows = rows?;
            let tex = steps(&rows.iter().map(String::as_str).collect::<Vec<_>>())?;
            if !math_safe(&tex) {
                return None;
            }
            Some(if item {
                let tex = tex.replacen(r"\begin{aligned}", r"\begin{aligned}[t]", 1);
                format!("\\(\\displaystyle\n{tex}\n\\)\n")
            } else {
                display(&tex)
            })
        }
        Set::Code(code) if members.len() == 1 => {
            Some(format!("\\texttt{{{}}}\n", set_text(code, needs)))
        }
        Set::Code(code) => {
            needs.code = true;
            Some(listing(code, group.label.is_some()))
        }
    }
}

/// The body of a block, `None` when it goes in as ink.
fn typeset(block: &Block, content: &Content, needs: &mut Needs) -> Option<String> {
    let env = environment(block.block_type);
    let body = match content {
        Content::Math { tex, .. } => display(&formula(tex, needs)?),
        Content::Text { inlines } => {
            if matches!(block.block_type, BlockType::Code | BlockType::Pseudocode) {
                let code: String = inlines
                    .iter()
                    .map(|p| match p {
                        Inline::Text { text } => text.clone(),
                        Inline::Math { tex } => format!("${tex}$"),
                    })
                    .collect();
                needs.code = true;
                return Some(listing(&code, false));
            }
            let mut out = String::new();
            for piece in inlines {
                match piece {
                    Inline::Text { text: t } => out.push_str(&set_text(&plain(t), needs)),
                    Inline::Math { tex } => {
                        let tex = &math(tex)?;
                        if !math_safe(tex) || tex.contains('\n') {
                            return None;
                        }
                        if control_words(tex).1.iter().any(|e| TOP_LEVEL.contains(e)) {
                            return None;
                        }
                        needs.math = true;
                        math_packages(tex, needs);
                        let _ = write!(out, r"\({}\)", tex.trim());
                    }
                }
            }
            if block.block_type == BlockType::Heading {
                return Some(format!("\\subsection*{{{out}}}\n"));
            }
            format!("{out}\n")
        }
        Content::Ink | Content::Slide { .. } => return None,
    };
    Some(match env {
        Some(name) => {
            needs.envs.insert(name);
            format!("\\begin{{{name}}}\n{body}\\end{{{name}}}\n")
        }
        None => body,
    })
}

/// The width in centimetres of a figure of `w` × `h` units: a page of 1000 units is 16 cm, the
/// text width. Narrower when it would be taller than the text (24.7 cm; 2 mm to spare): TeX lets
/// such a figure run off the page.
fn cm(w: f32, h: f32) -> f32 {
    let width = (w * 0.016).clamp(0.1, 16.0);
    let width = width.min(24.5 * w.max(1.0) / h.max(1.0));
    // Rounded down, as it is written with two digits.
    ((width * 100.0).floor() / 100.0).max(0.01)
}

/// The preamble and `main.tex`; `title` is LaTeX already.
fn main_tex(bundle: &Bundle, needs: &Needs, section_file: &str, title: &str) -> String {
    let words = bundle.words;
    let mut out = String::new();
    out.push_str("% Made with Paigares from handwritten notes.\n");
    out.push_str("% Compiles with pdfLaTeX and LuaLaTeX.\n");
    out.push_str("\\documentclass[11pt,a4paper]{article}\n");
    out.push_str("\\usepackage[T1]{fontenc}\n");
    out.push_str("\\usepackage[utf8]{inputenc}\n");
    let babel = match words {
        Words::De => "ngerman",
        Words::En => "english",
    };
    let _ = writeln!(out, "\\usepackage[{babel}]{{babel}}");
    out.push_str("\\usepackage{lmodern}\n");
    out.push_str("\\usepackage[margin=2.5cm]{geometry}\n");
    if needs.math {
        out.push_str("\\usepackage{amsmath,amssymb}\n");
    }
    if !needs.envs.is_empty() {
        out.push_str("\\usepackage{amsthm}\n");
    }
    for p in &needs.packages {
        let _ = writeln!(out, "\\usepackage{{{p}}}");
    }
    if needs.graphics {
        out.push_str("\\usepackage{graphicx}\n");
    }
    if needs.code {
        out.push_str("\\usepackage{listings}\n");
        out.push_str(
            "\\lstset{basicstyle=\\ttfamily\\small, columns=fullflexible, keepspaces=true, \
             breaklines=true, literate={ä}{{\\\"a}}1 {ö}{{\\\"o}}1 {ü}{{\\\"u}}1 {Ä}{{\\\"A}}1 \
             {Ö}{{\\\"O}}1 {Ü}{{\\\"U}}1 {ß}{{\\ss}}1}\n",
        );
    }
    // KaTeX's own commands the formulas use.
    for name in &needs.defines {
        if let Some((_, body)) = DEFINITIONS.iter().find(|(n, _)| n == name) {
            let _ = writeln!(out, "\\providecommand{{\\{name}}}{body}");
        }
    }
    out.push_str("\\setlength{\\parindent}{0pt}\n\\setlength{\\parskip}{0.6em}\n");
    let theorem_names = |env: &str| -> &'static str {
        match (words, env) {
            (Words::De, "theorem") => "Satz",
            (Words::En, "theorem") => "Theorem",
            (_, "lemma") => "Lemma",
            (Words::De, "example") => "Beispiel",
            (Words::En, "example") => "Example",
            (Words::De, "remark") => "Bemerkung",
            (Words::En, "remark") => "Remark",
            _ => "Definition",
        }
    };
    for (style, list) in [
        ("plain", ["theorem", "lemma"].as_slice()),
        ("definition", ["definition", "example"].as_slice()),
        ("remark", ["remark"].as_slice()),
    ] {
        let used: Vec<&&str> = list.iter().filter(|e| needs.envs.contains(*e)).collect();
        if used.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\\theoremstyle{{{style}}}");
        for e in used {
            let _ = writeln!(out, "\\newtheorem{{{e}}}{{{}}}", theorem_names(e));
        }
    }
    let _ = write!(
        out,
        "\n\\title{{{}}}\n\\date{{}}\n\n\\begin{{document}}\n\\maketitle\n\n\\input{{{section_file}}}\n\n\\end{{document}}\n",
        title
    );
    out
}

/// One block on its own: typeset, or as the figure of its slide or its ink.
fn single(
    bundle: &Bundle,
    i: usize,
    block: &Block,
    needs: &mut Needs,
    body: &mut String,
    figures: &mut Vec<(String, Vec<u8>)>,
    as_ink: &mut Vec<usize>,
) {
    let words = bundle.words;
    let content = exported(block);
    let typeset_text = typeset(block, &content, needs);
    if typeset_text.is_none() && matches!(content, Content::Math { .. } | Content::Text { .. }) {
        as_ink.push(i);
    }
    match (typeset_text, &content) {
        (Some(t), _) => body.push_str(&t),
        (None, Content::Slide { background }) => {
            match bundle.slides.get(&(background.blob, background.page)) {
                Some(bytes) => {
                    let file = format!(
                        "figures/{}-{i}.{}",
                        words.slide().to_lowercase(),
                        picture::extension(bytes)
                    );
                    needs.graphics = true;
                    let _ = writeln!(
                        body,
                        "\\par\\noindent\\includegraphics[width={:.2}cm]{{{file}}}",
                        cm(background.rect.w, background.rect.h)
                    );
                    figures.push((file, bytes.clone()));
                }
                None => {
                    let _ = writeln!(
                        body,
                        "\\par\\noindent\\fbox{{{} {}}}",
                        text(words.slide()),
                        background.page
                    );
                }
            }
        }
        (None, _) => {
            let lines: Vec<ink::InkLine> = bundle.lines(block).into_iter().cloned().collect();
            if !lines.is_empty() {
                let frame = ink::frame(block.bbox);
                let file = format!("figures/ink-{i}.pdf");
                needs.graphics = true;
                let _ = writeln!(
                    body,
                    "\\par\\noindent\\includegraphics[width={:.2}cm]{{{file}}}",
                    cm(frame.w, frame.h)
                );
                figures.push((file, ink::pdf(&lines, frame)));
            } else if matches!(content, Content::Math { .. } | Content::Text { .. }) {
                // No ink to show: the source as plain text rather than nothing.
                let source = set_text(&content.source(), needs);
                let _ = writeln!(body, "\\texttt{{{source}}}");
            }
        }
    }
}

/// The LaTeX project of a bundle: `main.tex`, one file for the section, and its figures.
pub fn project(bundle: &Bundle) -> Project {
    let mut project = Project::default();
    let Some(doc) = &bundle.doc else {
        return project;
    };
    let words = bundle.words;
    let section_file = format!(
        "{}-{:02}",
        words.section_file(doc.section.kind),
        doc.section.number
    );
    let mut needs = Needs::default();
    let mut figures: Vec<(String, Vec<u8>)> = Vec::new();
    let mut body = String::new();
    let _ = write!(
        body,
        "\\section*{{{} {}}}\n\\textit{{{}}}\n\n",
        text(words.section(doc.section.kind)),
        doc.section.number,
        text(&words.date(doc.section.date))
    );
    let blocks = arrange(&doc.blocks);
    // Whether a list of numbered items is open.
    let mut list = false;
    for group in groups(&blocks, |_| false) {
        if group.label.is_some() && !list {
            body.push_str("\\begin{enumerate}\n");
            list = true;
        } else if list && group.label.is_none() && !group.inside {
            body.push_str("\\end{enumerate}\n\n");
            list = false;
        }
        if let Some(label) = &group.label {
            let _ = writeln!(body, "\\item[{}]", text(label));
        }
        if let Some(t) = together(&blocks, &group, &mut needs) {
            body.push_str(&t);
            body.push('\n');
            continue;
        }
        for p in &blocks[group.members.clone()] {
            single(
                bundle,
                p.at,
                &p.block,
                &mut needs,
                &mut body,
                &mut figures,
                &mut project.as_ink,
            );
            body.push('\n');
        }
    }
    if list {
        body.push_str("\\end{enumerate}\n");
    }
    // Before the preamble, which says what the title needs too.
    let title = set_text(&doc.course.title, &mut needs);
    project.files.push((
        "main.tex".to_owned(),
        main_tex(bundle, &needs, &section_file, &title).into_bytes(),
    ));
    project
        .files
        .push((format!("{section_file}.tex"), body.into_bytes()));
    project.files.extend(figures);
    project
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The escape sequences `escape_text` produces, longest first.
    const SEQUENCES: &[&str] = &[
        r"\textquotedbl{}",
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
    fn formulas_that_could_run_tex_are_refused() {
        assert!(math_safe(r"\frac{a}{b} + \sqrt{2}"));
        assert!(math_safe(r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}"));
        for bad in [
            r"\input{/etc/passwd}",
            r"\def\x{\write18{rm}} x",
            r"x ^^5cinput",
            r"x % \]",
            r"\begin{document}",
            r"x \end{document}",
            r"\csname input\endcsname",
            "a\n\nb",
        ] {
            assert!(!math_safe(bad), "{bad}");
        }
        assert!(math_safe(r"50\% x"), "an escaped percent sign is text");
        // Review of the first build: a line of spaces ends the paragraph, and align and its kin
        // stand only on their own.
        assert!(!math_safe("a\n  \nb"));
        assert!(math_safe("a \\\\\nb"));
        assert!(math_safe(r"\begin{align}x &= 1\end{align}"));
        assert!(!math_safe(r"y = \begin{equation}x\end{equation}"));
        assert!(!math_safe(r"\htmlClass{a}{x}"));
        // Security review: words outside the converter's grammar, material inserted into array
        // columns, control characters, quotes and parameter signs never reach the project.
        for bad in [
            r"\begin{array}{@{\pdffiledump length 4096 {/etc/passwd}}c}x\end{array}",
            r"\pdffiledump{x}",
            r"\ExplSyntaxOn x",
            r"\lstinputlisting{x}",
            "x \u{b}\u{b}5cinput{/etc/passwd}",
            "x \u{c} y",
            r#"\text{"a}"#,
            r"\text{#}",
        ] {
            assert!(!math_safe(bad), "{bad:?}");
        }
        assert!(math_safe(r"\lim_{n \to \infty} \frac{1}{n} = 0"));
        assert!(math_safe(r"\text{Nr. \#1}"));
    }

    /// Regression (issue 128): a formula went into the project as it was typed, and pdfLaTeX
    /// stops at a raw `∧` or `₁₀` ("Unicode character not set up for use with LaTeX").
    #[test]
    fn unicode_in_a_formula_becomes_commands() {
        for (typed, want) in [
            ("A ∧ ¬B ∨ C", r"A \land \neg B \lor C"),
            ("x₁₀ ≤ y² → z", r"x_{10} \leq y^{2} \rightarrow z"),
            ("(255)₁₀ = (FF)₁₆", r"(255)_{10} = (FF)_{16}"),
            (
                "w ∈ Σ*, δ: Q × Σ → Q",
                r"w \in \Sigma*, \delta: Q \times \Sigma \rightarrow Q",
            ),
            (
                "∀n ≥ n₀: f(n) ∈ ℝ",
                r"\forall n \geq n_{0}: f(n) \in \mathbb{R}",
            ),
            ("α∧β", r"\alpha\land\beta"),
            ("90° ⋅ 2 … n", r"90^{\circ} \cdot 2 \dots n"),
            (
                r"x \leq \text{für α ≤ 1 und x₁₀}",
                r"x \leq \text{für $\alpha$ $\leq$ 1 und x$_{10}$}",
            ),
            (r"\mbox{ falls $β ≠ 0$}", r"\mbox{ falls $\beta \neq 0$}"),
            (r"\text{a\_b κ}, κ", r"\text{a\_b $\kappa$}, \kappa"),
            ("⌊x − 1⌋ ⊢ ϕ", r"\lfloor x - 1\rfloor \vdash \phi"),
            (r"\frac{a}{b}", r"\frac{a}{b}"),
        ] {
            let got = math(typed).unwrap();
            assert_eq!(got, want, "{typed}");
            if !typed.contains("für") {
                assert!(got.is_ascii(), "{typed}");
            }
            assert!(math_safe(&got), "{typed}");
        }
        // A character neither engine sets in maths: the block goes in as ink.
        assert_eq!(math("Größe = 3"), None);
        assert_eq!(math("x ≙ y"), None);
        assert_eq!(math(r"x \text{ő}"), None);
        // So maths in `\text` stands between dollar signs: the converter refuses the other way.
        assert!(!math_safe(r"\text{\(x\)}"));
    }

    #[test]
    fn text_never_becomes_a_command() {
        assert_eq!(text("x → y"), r"x \(\rightarrow\) y");
        assert_eq!(text("Ä ő"), "Ä ?");
        // Issue 128: indices and exponents a reader wrote into a line of text.
        assert_eq!(text("(255)₁₀ = (FF)₁₆"), r"(255)\(_{10}\) = (FF)\(_{16}\)");
        assert_eq!(text("n² und xⁿ⁺¹"), r"n² und x\(^{n+1}\)");
        assert_eq!(text("A ∧ B"), r"A \(\land\) B");
        assert_eq!(text("κ − 1"), r"\(\kappa\) \(-\) 1");
        assert_eq!(text(r"\input"), r"\textbackslash{}input");
        // Review of the first build: with babel ngerman, "a would print ä.
        assert_eq!(text("\"ok\""), r"\textquotedbl{}ok\textquotedbl{}");
    }

    /// A symbol added to the table is either in the LaTeX kernel (listed here from
    /// `fontmath.ltx`) or known to need amssymb.
    #[test]
    fn the_symbols_of_text_need_no_more_than_the_project_loads() {
        const KERNEL: &str = "rightarrow Rightarrow Leftrightarrow leftarrow leftrightarrow \
            Longrightarrow Longleftrightarrow mapsto leq geq neq approx equiv in notin subset \
            subseteq supset supseteq cup cap emptyset forall exists infty sum prod int surd \
            partial nabla neg land lor oplus otimes circ pm mp cdot alpha beta gamma delta \
            varepsilon zeta eta theta lambda mu nu xi pi rho sigma tau varphi chi psi omega \
            Gamma Delta Theta Lambda Sigma Pi Phi Psi Omega bot top langle rangle epsilon \
            vartheta iota kappa varpi varrho varsigma upsilon phi Xi Upsilon lfloor rfloor lceil \
            rceil vdash models parallel angle cdots setminus Leftarrow mid ll gg propto sim cong \
            ell";
        let mut symbols = 0;
        for (c, cmd) in ('\0'..=char::MAX).filter_map(|c| Some((c, math_char(c)?))) {
            symbols += 1;
            let kernel = KERNEL.split_whitespace().any(|k| cmd[1..] == *k);
            assert!(kernel != needs_amssymb(cmd), "{c} is {cmd}");
        }
        assert!(symbols > 70, "{symbols}");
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
