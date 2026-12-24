//! How the blocks of a lecture stand together (plan, "Erkennung, Satz und Export"): task numbers,
//! what stands side by side, steps of one calculation and lines of code. The panel and both
//! writers go by it.
//!
//! - **Task numbers.** "2   f(x) = …" is the second task, not twice f(x). A number at the start
//!   of a block counts as one only when the numbers of the lecture count up with it (1, 2, 3) or it
//!   has a closing parenthesis; in a formula it must also stand apart in the handwriting
//!   ([`set_apart`]). A number alone comes before what stands beside it.
//! - **Items.** What stands below a numbered line and further right belongs to its item.
//! - **Steps.** Formulas right below each other, each with a relation sign, are aligned at it.
//! - **Code.** Lines that read like program code keep their characters and their indentation.
//!
//! Nothing here changes a source text, a block's strokes or its region hash.

use std::ops::Range;

use paigares_model::ast::{Block, Content, Inline};
use paigares_model::ops::PageRect;
use paigares_model::{BlockType, DocId};

use crate::assemble::{exported, flows_on};
use crate::conv;

/// A number that starts a source text: its value, whether a parenthesis closes it, and its length
/// in bytes (all ASCII).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lead {
    value: u32,
    closed: bool,
    len: usize,
}

/// One or two digits at the start of `source`, with `.` or `)` after them, and nothing that makes
/// them part of a longer number.
fn lead(source: &str) -> Option<Lead> {
    let b = source.as_bytes();
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if !(1..=2).contains(&digits) || b[0] == b'0' {
        return None;
    }
    let mark = b.get(digits).copied();
    let len = digits + usize::from(matches!(mark, Some(b'.' | b')')));
    let next = b.get(len).copied();
    if matches!(mark, Some(b'.' | b',' | b':')) && next.is_some_and(|c| c.is_ascii_digit())
        || matches!(mark, Some(b',' | b':'))
    {
        return None;
    }
    Some(Lead {
        value: source[..digits].parse().ok()?,
        closed: mark == Some(b')'),
        len,
    })
}

/// What a formula says after its number, without the blanks between them. `None` when that is no
/// formula of its own: "2 + 3" has no number to set apart.
fn after(tex: &str, len: usize) -> Option<&str> {
    let mut rest = tex.get(len..)?.trim_start();
    while let Some(r) = [r"\quad", r"\qquad", r"\ ", r"\,", r"\;", r"\:", "~"]
        .iter()
        .find_map(|s| rest.strip_prefix(s))
    {
        rest = r.trim_start();
    }
    let binary = [
        "=",
        "+",
        "-",
        "*",
        "/",
        "<",
        ">",
        "^",
        "_",
        "&",
        "|",
        "!",
        ",",
        ".",
        ")",
        r"\cdot",
        r"\times",
        r"\le",
        r"\ge",
        r"\ne",
        r"\approx",
        r"\equiv",
        r"\%",
        r"\pm",
        r"\in",
        r"\mid",
        r"\to",
        r"\Rightarrow",
        r"\rightarrow",
        r"\\",
        r"\circ",
    ];
    // `\int`, `\inf`, `\left` and `\neg` start a formula; `\in`, `\le` and `\ne` do not.
    let starts = |s: &&str| {
        rest.strip_prefix(*s).is_some_and(|r| {
            !(s.len() > 2
                && s.starts_with('\\')
                && r.starts_with(|c: char| c.is_ascii_alphabetic()))
        })
    };
    // "+, -, =" lists signs.
    let signs = rest.trim_start_matches(|c: char| !c.is_ascii_alphanumeric() && c != ',');
    let lists = !rest.starts_with(',') && signs.starts_with(',');
    if rest.is_empty() || !lists && binary.iter().any(starts) {
        return None;
    }
    conv::convert(rest, true).ok().map(|_| rest)
}

/// The formula a block starts with.
fn first_formula(content: &Content) -> Option<&str> {
    match content {
        Content::Math { tex, .. } => Some(tex),
        Content::Text { inlines } => match inlines.first() {
            Some(Inline::Math { tex }) => Some(tex),
            _ => None,
        },
        Content::Ink | Content::Slide { .. } => None,
    }
}

/// How long the number is that stands apart at the start of the block's first formula
/// ([`Block::lead`]): the formula starts with one, and in the ink a gap follows it that is wide
/// against its height. `boxes` are the block's strokes.
pub(crate) fn set_apart(content: &Content, boxes: &[PageRect]) -> Option<u32> {
    let tex = first_formula(content)?;
    let l = lead(tex)?;
    after(tex, l.len)?;
    let mut boxes = boxes.to_vec();
    boxes.sort_by(|a, b| a.x.total_cmp(&b.x));
    let digits = tex.bytes().take_while(u8::is_ascii_digit).count();
    let first = boxes.first()?;
    let (left, mut right) = (first.x, first.x + first.w);
    let (mut top, mut bottom) = (first.y, first.y + first.h);
    for (n, b) in boxes.iter().enumerate().skip(1) {
        let height = bottom - top;
        if n >= digits && b.x - right >= 0.6 * height {
            // "3x   = 18" has a gap too, behind more than a number.
            let strokes = 2 * digits + usize::from(l.len > digits);
            let width = 1.5 * height * l.len as f32;
            return (n <= strokes && right - left <= width).then_some(l.len as u32);
        }
        right = right.max(b.x + b.w);
        top = top.min(b.y);
        bottom = bottom.max(b.y + b.h);
    }
    None
}

fn right(r: PageRect) -> f32 {
    r.x + r.w
}

/// Whether two boxes stand on one line: they share at least half the height of the lower one.
fn level(a: PageRect, b: PageRect) -> bool {
    let shared = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    shared >= 0.5 * a.h.min(b.h)
}

/// Whether `b` stands on the line of `a`, to its right.
fn beside(a: &Block, b: &Block) -> bool {
    a.page == b.page
        && !a.strokes.is_empty()
        && !b.strokes.is_empty()
        && level(a.bbox, b.bbox)
        && b.bbox.x >= right(a.bbox) - 0.2 * a.bbox.h
}

/// Whether the number `a` belongs to `b`: they share a line, or `b` starts right below the number
/// and further right, as a matrix does.
fn heads(a: &Block, b: &Block) -> bool {
    let (n, t) = (a.bbox, b.bbox);
    beside(a, b)
        || a.page == b.page
            && !b.strokes.is_empty()
            && t.x >= right(n)
            && (-n.h..=2.0 * n.h).contains(&(t.y - (n.y + n.h)))
}

fn wraps(t: BlockType) -> bool {
    matches!(
        t,
        BlockType::Paragraph | BlockType::Math | BlockType::Matrix
    )
}

/// The number a block may start with, and whether it is nothing else.
fn candidate(block: &Block) -> Option<(Lead, bool)> {
    if !wraps(block.block_type) {
        return None;
    }
    if let Some(tex) = first_formula(&block.content) {
        let l = lead(tex)?;
        let alone =
            tex.trim_end().len() == l.len && formula(&block.content).as_deref() == Some(tex);
        return (alone || block.lead.is_some()).then_some((l, alone));
    }
    let Content::Text { inlines } = &block.content else {
        return None;
    };
    let Some(Inline::Text { text }) = inlines.first() else {
        return None;
    };
    let l = lead(text)?;
    let rest = &text[l.len..];
    let alone = rest.trim().is_empty() && inlines.len() == 1;
    (alone || rest.starts_with(char::is_whitespace)).then_some((l, alone))
}

/// A block at its place in the lecture.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Its place in the list [`arrange`] was given.
    pub at: usize,
    /// The block, with `lead`, `code` and `continues` settled.
    pub block: Block,
    /// The task number it starts with, as written ("2", "13)"), and whether it holds nothing else.
    number: Option<(String, bool)>,
}

/// Puts the blocks of a lecture in the order they are read in and settles which of them start
/// with a task number and which are lines of code. `lead` stays only on formulas with a task
/// number, `code` gets the indentation of a line, and neither goes on with the paragraph above.
pub fn arrange(blocks: &[Block]) -> Vec<Placed> {
    let mut out: Vec<Placed> = blocks
        .iter()
        .enumerate()
        .map(|(at, block)| Placed {
            at,
            block: block.clone(),
            number: None,
        })
        .collect();
    // A number alone goes before the first block that stands on its line, to its right.
    for i in 0..out.len() {
        let number = &out[i].block;
        if !matches!(candidate(number), Some((_, true))) {
            continue;
        }
        let row = out[..i]
            .iter()
            .rposition(|p| !level(number.bbox, p.block.bbox) || p.block.page != number.page)
            .map_or(0, |n| n + 1);
        if let Some(first) = (row..i).find(|n| beside(number, &out[*n].block)) {
            out[first..=i].rotate_right(1);
        }
    }
    let numbers = numbers(&out);
    for (p, number) in out.iter_mut().zip(numbers) {
        if number.is_none() {
            p.block.lead = None;
        }
        p.number = number;
        p.block.code =
            (p.block.block_type == BlockType::Paragraph && is_code(&p.block.content)).then_some(0);
        if p.number.is_some() || p.block.code.is_some() {
            p.block.continues = None;
        }
    }
    let mut i = 0;
    while i < out.len() {
        let end = listing_end(&out, i);
        let depths = indents(&out[i..end]);
        for (p, depth) in out[i..end].iter_mut().zip(depths) {
            p.block.code = Some(depth);
        }
        i = end.max(i + 1);
    }
    out
}

/// The task number of every block, and whether the block holds nothing else.
fn numbers(blocks: &[Placed]) -> Vec<Option<(String, bool)>> {
    let mut found: Vec<Option<(Lead, bool)>> = Vec::with_capacity(blocks.len());
    for (i, p) in blocks.iter().enumerate() {
        // "14   1. Beispiele": the text beside a number has none of its own.
        let taken = i > 0
            && matches!(found[i - 1], Some((_, true)))
            && beside(&blocks[i - 1].block, &p.block);
        let next = blocks.get(i + 1);
        found.push(candidate(&p.block).filter(|(_, alone)| {
            !taken && (!alone || next.is_some_and(|n| heads(&p.block, &n.block)))
        }));
    }
    let values: Vec<(usize, u32)> = found
        .iter()
        .enumerate()
        .filter_map(|(i, f)| f.map(|(l, _)| (i, l.value)))
        .collect();
    let mut out = vec![None; blocks.len()];
    for (n, (i, value)) in values.iter().enumerate() {
        let Some((l, alone)) = found[*i] else {
            continue;
        };
        // One line in between may start with a number that is no task number.
        let before = &values[n.saturating_sub(2)..n];
        let behind = &values[n + 1..values.len().min(n + 3)];
        if l.closed
            || before.iter().any(|(_, v)| v + 1 == *value)
            || behind.iter().any(|(_, v)| *v == value + 1)
        {
            let source = blocks[*i].block.content.source();
            let label = source.trim_start_matches('$')[..l.len].to_owned();
            out[*i] = Some((label, alone));
        }
    }
    out
}

/// Whether a line of text reads like program code: it ends as a statement, a block or a tag does,
/// or it assigns to a declared name. Prose with a semicolon at its end does not, nor does a set in
/// braces.
fn is_code(content: &Content) -> bool {
    let Content::Text { inlines } = content else {
        return false;
    };
    let [Inline::Text { text }] = inlines.as_slice() else {
        return false;
    };
    let t = lead(text)
        .filter(|l| text[l.len..].starts_with(' '))
        .map_or(text.as_str(), |l| &text[l.len..])
        .trim();
    if matches!(t, "{" | "}" | "};" | "});" | ");") {
        return true;
    }
    // "<p class=…>" and "</ul>", not the product "<u, v>".
    let tag = t.strip_prefix('<').is_some_and(|r| {
        let name = r.trim_start_matches('/');
        let rest = name.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
        name.starts_with(|c: char| c.is_ascii_alphabetic())
            && rest.starts_with(['>', ' ', '/'])
            && rest.contains('>')
    });
    // "h1 { color: red }", not the set "M = { x : x > 0 }".
    let rule = t.ends_with('}')
        && t.split_once('{').is_some_and(|(name, inner)| {
            inner.contains(';')
                || !name.trim().is_empty() && !name.contains(['=', '∈']) && inner.contains(": ")
        });
    if tag || rule || t.ends_with('{') {
        return true;
    }
    if t.contains("();") || t.contains("=>") && t.contains("()") {
        return true;
    }
    let word = t.split(|c: char| !c.is_ascii_alphanumeric()).next();
    let after = |w: &str| t[w.len()..].starts_with([' ', ';', '[']);
    let keyword = word.is_some_and(|w| {
        const KEYWORDS: [&str; 18] = [
            "int", "double", "float", "boolean", "bool", "char", "String", "public", "private",
            "static", "const", "let", "var", "return", "import", "def", "break", "continue",
        ];
        KEYWORDS.contains(&w) && after(w)
    });
    let property = t.split_once(": ").is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')
    });
    if t.ends_with(';') {
        return keyword || property || t.contains('=') || t.ends_with(");");
    }
    keyword && t.contains('=')
}

/// The characters of a line of code: what the reader writes for typed signs goes back to them.
fn code_text(content: &Content) -> String {
    let mut out = String::new();
    for c in content.source().chars() {
        match c {
            '≠' => out.push_str("!="),
            '≤' => out.push_str("<="),
            '≥' => out.push_str(">="),
            '“' | '”' | '„' => out.push('"'),
            '‘' | '’' => out.push('\''),
            c => out.push(c),
        }
    }
    out
}

/// Where the listing that starts at `i` ends: lines of code right below each other, on one page
/// and with no task number between them. `i` itself when no code stands there.
fn listing_end(blocks: &[Placed], i: usize) -> usize {
    let lines = blocks[i..].iter().enumerate().take_while(|(n, p)| {
        p.block.code.is_some()
            && p.block.page == blocks[i].block.page
            && (*n == 0 || p.number.is_none())
    });
    i + lines.count()
}

/// How deep each line of a listing is indented: by its braces when it has blocks in braces, else
/// by where its handwriting starts.
fn indents(lines: &[Placed]) -> Vec<u32> {
    const DEEPEST: u32 = 8;
    let texts: Vec<String> = (lines.iter())
        .map(|p| code_text(&body(p)).trim().to_owned())
        .collect();
    if texts.iter().any(|t| t.ends_with('{')) {
        let mut open = 0i32;
        return texts
            .iter()
            .map(|t| {
                let closing = t.chars().take_while(|c| *c == '}').count() as i32;
                let depth = (open - closing).max(0);
                let braces = |c: char| t.matches(c).count() as i32;
                open = (open + braces('{') - braces('}')).max(0);
                (depth as u32).min(DEEPEST)
            })
            .collect();
    }
    // Page units (20 are 3.4 mm): nobody writes two lines at exactly the same edge.
    let (deeper, back) = (20.0, 12.0);
    let mut edges: Vec<f32> = lines.iter().map(|p| p.block.bbox.x).collect();
    if lines.first().is_some_and(|p| p.number.is_some()) {
        // The number stands left of the code: it says nothing about its indentation.
        edges[0] = edges.iter().copied().skip(1).fold(f32::MAX, f32::min);
    }
    let mut columns: Vec<f32> = Vec::new();
    edges
        .iter()
        .map(|x| {
            while columns.len() > 1 && columns.last().is_some_and(|c| *x < c - back) {
                columns.pop();
            }
            if columns.last().is_none_or(|c| *x > c + deeper) {
                columns.push(*x);
            }
            (columns.len() as u32 - 1).min(DEEPEST)
        })
        .collect()
}

/// What a formula says and where its first relation sign stands, for [`Set::Steps`]: the byte
/// before which the alignment goes. `None` for a formula that has none outside its braces and
/// environments, or that brings rows of its own.
fn relation(tex: &str) -> Option<usize> {
    let words = [
        r"\approx",
        r"\equiv",
        r"\leq",
        r"\geq",
        r"\le",
        r"\ge",
        r"\neq",
        r"\ne",
        r"\iff",
        r"\Leftrightarrow",
        r"\Rightarrow",
        r"\implies",
        r"\sim",
        r"\cong",
    ];
    if tex.contains(r"\tag") || tex.contains('\n') {
        return None;
    }
    let (mut depth, mut found, mut i) = (0i32, None, 0);
    while i < tex.len() {
        let rest = &tex[i..];
        let c = rest.chars().next()?;
        if c == '\\' {
            let name = rest[1..]
                .chars()
                .take_while(char::is_ascii_alphabetic)
                .count();
            if name == 0 {
                if depth == 0 && rest.starts_with(r"\\") {
                    return None;
                }
                i += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
                continue;
            }
            let word = &rest[..=name];
            match word {
                r"\begin" | r"\left" => depth += 1,
                r"\end" | r"\right" => depth -= 1,
                w if depth == 0 && found.is_none() && words.contains(&w) => found = Some(i),
                _ => {}
            }
            i += word.len();
            continue;
        }
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            '&' if depth == 0 => return None,
            '=' | '<' | '>' if depth == 0 && found.is_none() => found = Some(i),
            _ => {}
        }
        i += c.len_utf8();
    }
    found.filter(|_| depth == 0)
}

/// The formula a block is, when it is nothing else. A line of text may consist of formulas only:
/// "5y = 25   | : 5".
pub(crate) fn formula(content: &Content) -> Option<String> {
    match content {
        Content::Math { tex, .. } => Some(tex.clone()),
        Content::Text { inlines } => {
            let mut parts = Vec::new();
            for piece in inlines {
                match piece {
                    Inline::Math { tex } => parts.push(tex.as_str()),
                    Inline::Text { text } if text.trim().is_empty() => {}
                    Inline::Text { .. } => return None,
                }
            }
            (!parts.is_empty()).then(|| parts.join(r" \ "))
        }
        Content::Ink | Content::Slide { .. } => None,
    }
}

/// The steps of a calculation as one formula: each on a row of its own, aligned at its relation
/// sign. The first may have none when the second starts with its own. `None` when they are no
/// such steps.
pub(crate) fn steps(rows: &[&str]) -> Option<String> {
    let at: Vec<Option<usize>> = rows.iter().map(|tex| relation(tex)).collect();
    let mut out = Vec::with_capacity(rows.len());
    for (n, tex) in rows.iter().enumerate() {
        let at = match at[n] {
            Some(at) => at,
            None if n == 0 && at.get(1) == Some(&Some(0)) && !tex.contains(['&', '\n']) => 0,
            None => return None,
        };
        out.push(format!("{} &{}", tex[..at].trim(), tex[at..].trim()));
    }
    Some(format!(
        "\\begin{{aligned}}\n{}\n\\end{{aligned}}",
        out.join(" \\\\\n")
    ))
}

/// Blocks that are set together, by their places among the arranged blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Set {
    /// A block, or handwritten lines of one paragraph.
    Lines,
    /// Blocks side by side on one line.
    Row,
    /// Formulas aligned at their relation signs.
    Steps,
    /// Lines of code with their indentation.
    Code(String),
}

/// A [`Set`] and its place among the numbered items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Group {
    /// The task number it starts with, as written.
    pub label: Option<String>,
    /// The block that holds nothing but that number.
    pub number: Option<usize>,
    /// It belongs to the numbered item above it.
    pub inside: bool,
    /// The blocks in it, without `number`.
    pub members: Range<usize>,
    /// How they stand together.
    pub set: Set,
}

/// What a block exports as, without the task number it starts with.
pub(crate) fn body(p: &Placed) -> Content {
    let mut content = exported(&p.block);
    if p.number.is_none() {
        return content;
    }
    let cut = |tex: &mut String| {
        if let Some(rest) = p.block.lead.and_then(|n| after(tex, n as usize)) {
            *tex = rest.to_owned();
        }
    };
    match &mut content {
        Content::Math { tex, .. } => cut(tex),
        Content::Text { inlines } => match inlines.first_mut() {
            Some(Inline::Math { tex }) => cut(tex),
            Some(Inline::Text { text }) => {
                if let Some(l) = lead(text) {
                    *text = text[l.len..].trim_start().to_owned();
                }
            }
            None => {}
        },
        Content::Ink | Content::Slide { .. } => {}
    }
    content
}

/// Groups arranged blocks for a writer. `ink` names those that go in as ink whatever they show.
pub(crate) fn groups(blocks: &[Placed], ink: impl Fn(&Placed) -> bool) -> Vec<Group> {
    let set = |i: usize| !ink(&blocks[i]) && blocks[i].block.status.exports_typeset();
    let numbered = |i: usize| set(i) && blocks[i].number.is_some();
    let mut out: Vec<Group> = Vec::new();
    // Where the number of the running item stands.
    let mut item: Option<(PageRect, DocId)> = None;
    let mut i = 0;
    while i < blocks.len() {
        let (mut label, mut number) = (None, None);
        if let Some((l, alone)) = blocks[i].number.as_ref().filter(|_| set(i)) {
            label = Some(l.clone());
            item = Some((blocks[i].block.bbox, blocks[i].block.page));
            if *alone && i + 1 < blocks.len() {
                number = Some(i);
                i += 1;
            }
        }
        let first = &blocks[i].block;
        let inside = label.is_none()
            && first.block_type != BlockType::Heading
            && !first.strokes.is_empty()
            && item.is_some_and(|(at, page)| {
                first.bbox.x > at.x + if page == first.page { 20.0 } else { 60.0 }
            });
        if !inside && label.is_none() {
            item = None;
        }
        let run = i..(i + 1..blocks.len())
            .find(|n| numbered(*n) || !set(*n) || blocks[*n].block.page != first.page)
            .unwrap_or(blocks.len());
        let (end, set) = if set(i) {
            together(&blocks[run])
        } else {
            (1, Set::Lines)
        };
        out.push(Group {
            label,
            number,
            inside,
            members: i..i + end,
            set,
        });
        i += end;
    }
    out
}

/// How many of `blocks` are set together with the first of them, and how. All of them export as
/// typeset, stand on one page, and none but the first has a task number.
fn together(blocks: &[Placed]) -> (usize, Set) {
    let code = listing_end(blocks, 0);
    if code > 0 {
        let lines: Vec<String> = blocks[..code]
            .iter()
            .map(|p| {
                let depth = p.block.code.unwrap_or(0) as usize;
                format!("{}{}", "    ".repeat(depth), code_text(&body(p)).trim())
            })
            .collect();
        return (code, Set::Code(lines.join("\n")));
    }
    // Whether block `n` stands beside the one before it.
    let in_line = |n: usize| {
        blocks.get(n).is_some_and(|p| {
            p.block.code.is_none()
                && wraps(p.block.block_type)
                && wraps(blocks[n - 1].block.block_type)
                && beside(&blocks[n - 1].block, &p.block)
        })
    };
    let count =
        |goes_on: &dyn Fn(usize) -> bool| 1 + (1..blocks.len()).take_while(|n| goes_on(*n)).count();
    let row = count(&in_line);
    if row > 1 {
        return (row, Set::Row);
    }
    let contents: Vec<Content> = blocks.iter().map(body).collect();
    let steps = count(&|n| {
        let (Some(a), Some(b)) = (formula(&contents[n - 1]), formula(&contents[n])) else {
            return false;
        };
        let (over, under) = (blocks[n - 1].block.bbox, blocks[n].block.bbox);
        steps(&[&a, &b]).is_some()
            && under.y - (over.y + over.h) <= 3.0 * over.h.max(under.h)
            && over.x < right(under)
            && under.x < right(over)
            // The first of a row stays with its row.
            && !in_line(n + 1)
    });
    if steps > 1 {
        return (steps, Set::Steps);
    }
    let lines = count(&|n| flows_on(&blocks[n - 1].block, &blocks[n].block));
    (lines, Set::Lines)
}

#[cfg(test)]
mod tests {
    use paigares_model::ast::BlockStatus;
    use paigares_model::{Id, StrokeId};

    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> PageRect {
        PageRect { x, y, w, h }
    }

    fn block(n: u64, block_type: BlockType, content: Content, bbox: PageRect) -> Block {
        Block {
            key: n.to_string(),
            page: DocId(Id::from_u128(7)),
            page_number: 1,
            block_type,
            bbox,
            strokes: vec![StrokeId(Id::v7(1_797_400_000_000 + n, [1; 10]))],
            region: None,
            status: BlockStatus::Read,
            content,
            tok_conf: vec![],
            uncertain: vec![],
            alts: vec![],
            origin: None,
            continues: None,
            lead: None,
            code: None,
        }
    }

    fn text(n: u64, t: &str, bbox: PageRect) -> Block {
        let inlines = vec![Inline::Text { text: t.to_owned() }];
        block(n, BlockType::Paragraph, Content::Text { inlines }, bbox)
    }

    fn math(n: u64, tex: &str, lead: Option<u32>, bbox: PageRect) -> Block {
        let tex = tex.to_owned();
        let content = Content::Math { tex, display: true };
        let mut b = block(n, BlockType::Math, content, bbox);
        b.lead = lead;
        b
    }

    fn keys(blocks: &[Placed]) -> Vec<&str> {
        blocks.iter().map(|p| p.block.key.as_str()).collect()
    }

    fn sets(blocks: &[Placed]) -> Vec<(Option<String>, bool, Range<usize>, Set)> {
        groups(blocks, |_| false)
            .into_iter()
            .map(|g| (g.label, g.inside, g.members, g.set))
            .collect()
    }

    #[test]
    fn a_number_stands_apart_only_with_a_gap_behind_it() {
        let apart = |tex: &str, xs: &[(f32, f32)]| {
            let boxes: Vec<PageRect> = xs.iter().map(|(x, w)| rect(*x, 0.0, *w, 20.0)).collect();
            let tex = tex.to_owned();
            set_apart(&Content::Math { tex, display: true }, &boxes)
        };
        // "2     f(x)", "2f(x)", "5y    = 25", "12    T(n)".
        assert_eq!(apart("2 f(x)", &[(0.0, 14.0), (50.0, 12.0)]), Some(1));
        assert_eq!(apart("2 f(x)", &[(0.0, 14.0), (18.0, 12.0)]), None);
        let wide = [(0.0, 15.0), (22.0, 8.0), (26.0, 10.0), (75.0, 15.0)];
        assert_eq!(apart("5y = 25", &wide), None);
        let two = [(0.0, 5.0), (12.0, 14.0), (60.0, 14.0)];
        assert_eq!(apart(r"12 \quad T(n)", &two), Some(2));
        // No formula of its own is left: a sum, a decimal.
        assert_eq!(apart("2 + 3", &[(0.0, 14.0), (50.0, 12.0)]), None);
        assert_eq!(apart("2.5 x", &[(0.0, 14.0), (50.0, 12.0)]), None);
        let signs = [(0.0, 14.0), (50.0, 12.0)];
        assert_eq!(apart(r"4 +, -, \cdot", &signs), Some(1));
    }

    #[test]
    fn numbers_count_up_or_belong_to_the_formula() {
        let counted = arrange(&[
            text(
                1,
                "1 Ein Baum hat eine Wurzel.",
                rect(50.0, 0.0, 400.0, 30.0),
            ),
            math(2, "2 f(x) = 1", Some(1), rect(50.0, 60.0, 200.0, 30.0)),
        ]);
        assert_eq!(counted[1].block.lead, Some(1));
        let Content::Math { tex, .. } = body(&counted[1]) else {
            panic!("a formula stays one")
        };
        assert_eq!(tex, "f(x) = 1");
        // Alone, "2   f(x)" may be twice f(x): nothing is taken off.
        let alone = arrange(&[math(
            1,
            "2 f(x) = 1",
            Some(1),
            rect(50.0, 60.0, 200.0, 30.0),
        )]);
        assert_eq!(alone[0].block.lead, None);
        assert_eq!(sets(&alone)[0].0, None);
    }

    #[test]
    fn a_number_alone_comes_before_what_it_numbers() {
        // The fraction starts above its number; the matrix right below its own.
        let blocks = arrange(&[
            math(1, r"\frac{1}{2} = x", None, rect(120.0, 0.0, 200.0, 60.0)),
            text(2, "1", rect(50.0, 20.0, 12.0, 20.0)),
            text(3, "2", rect(50.0, 100.0, 12.0, 20.0)),
            math(4, "A = B", None, rect(120.0, 126.0, 200.0, 60.0)),
        ]);
        assert_eq!(keys(&blocks), ["2", "1", "3", "4"]);
        let label = |l: &str| Some(l.to_owned());
        assert_eq!(
            sets(&blocks),
            [
                (label("1"), false, 1..2, Set::Lines),
                (label("2"), false, 3..4, Set::Lines)
            ]
        );
    }

    #[test]
    fn a_line_with_a_number_starts_a_paragraph() {
        let mut second = text(2, "2 Ein Stapel hat", rect(50.0, 40.0, 400.0, 30.0));
        second.continues = Some(true);
        let mut third = text(3, "genau ein Ende", rect(90.0, 80.0, 400.0, 30.0));
        third.continues = Some(true);
        let first = text(1, "1 Heute", rect(50.0, 0.0, 400.0, 30.0));
        let blocks = arrange(&[first, second, third]);
        let members: Vec<_> = sets(&blocks).into_iter().map(|s| s.2).collect();
        assert_eq!(members, [0..1, 1..3]);
    }

    #[test]
    fn steps_are_aligned_at_their_relation() {
        let blocks = arrange(&[
            math(1, r"(p + q)^2", None, rect(50.0, 0.0, 200.0, 30.0)),
            math(2, "= p^2 + r", None, rect(50.0, 40.0, 200.0, 30.0)),
            math(3, "= s", None, rect(50.0, 80.0, 60.0, 30.0)),
            // Far below: a formula of its own.
            math(4, "x = 1", None, rect(50.0, 400.0, 60.0, 30.0)),
        ]);
        let all = sets(&blocks);
        assert_eq!((all[0].2.clone(), &all[0].3), (0..3, &Set::Steps));
        assert_eq!(all[1].2, 3..4);
        assert_eq!(
            steps(&["5y - 4 = 21", r"f(a = b) \le 6"]).unwrap(),
            "\\begin{aligned}\n5y - 4 &= 21 \\\\\nf(a = b) &\\le 6\n\\end{aligned}"
        );
        assert_eq!(steps(&["x + y", "y = 3"]), None);
    }

    #[test]
    fn code_keeps_its_lines_and_its_indentation() {
        let line = |n: u64, t: &str, x: f32| text(n, t, rect(x, n as f32 * 40.0, 200.0, 25.0));
        // By its braces, however crooked the lines stand.
        let java = arrange(&[
            line(1, "for (int i = 0; i < 3; i++) {", 50.0),
            line(2, "if (i ≠ 2) {", 70.0),
            line(3, "print(i);", 68.0),
            line(4, "}", 90.0),
            line(5, "}", 40.0),
        ]);
        let expected =
            "for (int i = 0; i < 3; i++) {\n    if (i != 2) {\n        print(i);\n    }\n}";
        assert_eq!(sets(&java)[0].3, Set::Code(expected.to_owned()));
        let depths: Vec<_> = java.iter().map(|p| p.block.code).collect();
        assert_eq!(depths, [Some(0), Some(1), Some(2), Some(1), Some(0)]);
        // Without braces by where the lines start.
        let html = arrange(&[
            line(1, "<ul>", 50.0),
            line(2, "<li>Eins</li>", 85.0),
            line(3, "</ul>", 56.0),
        ]);
        let expected = "<ul>\n    <li>Eins</li>\n</ul>";
        assert_eq!(sets(&html)[0].3, Set::Code(expected.to_owned()));
    }

    #[test]
    fn prose_is_no_code() {
        for prose in [
            "Der Zähler springt zurück auf null.",
            "Die Rückgabe (return) beendet die Methode;",
            "int ist ein primitiver Datentyp",
            "Der Puffer ist voll, deshalb wartet der Prozess.",
            "A < B und B < C, also A < C",
            "M = { x : x > 0 }",
            "{1, 2, 3}",
            "<u, v> = 0 heißt senkrecht",
            "C++ ist schneller",
            "A => B",
            "günstig, aber langsam;",
        ] {
            let t = text(1, prose, rect(0.0, 0.0, 10.0, 10.0));
            assert!(!is_code(&t.content), "{prose}");
        }
        for code in [
            "int n = 0",
            "8 return a;",
            "h1 { color: #111 }",
            "<p>Hallo</p>",
        ] {
            let t = text(1, code, rect(0.0, 0.0, 10.0, 10.0));
            assert!(is_code(&t.content), "{code}");
        }
    }
}
