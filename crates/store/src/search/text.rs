//! Words, their spellings, typo matching, scores and snippets: the proven rules of 0.3's
//! `crates/paigares-core/src/search.rs`, ported unchanged where they decide what is found and
//! how it ranks.
//!
//! Forgiving on purpose. Umlauts may be typed as they are, without the dots or spelled out
//! (Übergänge, ubergange, uebergaenge), and a query word of four letters or more also finds
//! words, or the start of words, within one edit (two from eight letters on). Words of four
//! letters or more are also found inside longer words (German compounds: "automat" in
//! "Kellerautomat"). Text is counted in characters; letters, spaces and case folding follow
//! Python's rules, as 0.3's did, so both find the same.

use std::collections::HashMap;
use std::iter;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::{canonical_combining_class, is_combining_mark};

/// Most query words; the rest of a longer query is ignored.
pub(crate) const MAX_WORDS: usize = 12;
/// About this many characters of text around the first match.
pub(crate) const SNIPPET: usize = 120;
/// A title ranks this much above other text with the same match.
pub(crate) const TITLE_BONUS: i64 = 5;
/// The best score a line can get without the title bonus.
pub(crate) const SCORE_MAX: i64 = 100;

// ------------------------------------------------------------------ characters as Python sees them

/// A letter or digit as Python's `re` sees it (`[^\W_]`, the same as str.isalnum): Rust's
/// alphabetic also counts combining marks and circled letters, which Python leaves out.
fn is_alnum(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    (c.is_alphabetic() || c.is_numeric())
        && !is_combining_mark(c)
        && !matches!(c, '\u{24B6}'..='\u{24E9}' | '\u{1F130}'..='\u{1F149}' | '\u{1F150}'..='\u{1F169}'
                        | '\u{1F170}'..='\u{1F189}')
}

/// Combining accents that may follow the letters of a word: Python's `re` does not count them
/// as letters.
fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}'
                | '\u{FE20}'..='\u{FE2F}')
}

/// Whitespace as Python's str.split() sees it: Rust's, and the ASCII separators \x1c to \x1f.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python's str.casefold for one character (full case folding, so ß is ss). Rust has no case
/// folding, but lower case, then upper case, then lower case again comes to the same, except
/// that the dotless i stays as it is and Cherokee folds to upper case. Checked against Python
/// for every character of Unicode 15.1 (0.3).
fn casefold(c: char, out: &mut String) {
    match c {
        _ if c.is_ascii() => out.push(c.to_ascii_lowercase()),
        'ı' => out.push(c),
        '\u{13A0}'..='\u{13F5}' | '\u{13F8}'..='\u{13FD}' | '\u{AB70}'..='\u{ABBF}' => {
            out.extend(c.to_uppercase())
        }
        _ => out.extend(
            c.to_lowercase()
                .flat_map(char::to_uppercase)
                .flat_map(char::to_lowercase),
        ),
    }
}

/// The words of a text, each with the position (in characters) of its first character. A word:
/// letters and digits, with any combining accents that follow them.
pub(crate) fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut chars = text.char_indices().enumerate().peekable();
    iter::from_fn(move || {
        let (pos, start) = loop {
            let (pos, (start, c)) = chars.next()?;
            if is_alnum(c) {
                break (pos, start);
            }
        };
        let mut end = text.len();
        while let Some(&(_, (at, c))) = chars.peek() {
            if !is_alnum(c) && !is_accent(c) {
                end = at;
                break;
            }
            chars.next();
        }
        Some((pos, &text[start..end]))
    })
}

fn strip_marks(s: &str) -> impl Iterator<Item = char> + '_ {
    s.nfkd().filter(|&c| canonical_combining_class(c) == 0)
}

fn alnum_only(chars: impl Iterator<Item = char>) -> String {
    chars.filter(|&c| is_alnum(c)).collect()
}

/// One word three ways: as written (NFKC, case-folded, so ß is ss), without accents
/// (Übergänge: ubergange) and with the umlauts spelled out (uebergaenge).
pub(crate) fn forms(token: &str) -> [String; 3] {
    if token.is_ascii() {
        // The common case: nothing to compose, fold or strip.
        let base: String = token
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        return [base.clone(), base.clone(), base];
    }
    let mut base = String::with_capacity(token.len());
    for c in token.nfkc() {
        casefold(c, &mut base);
    }
    let mut spelled = String::with_capacity(base.len() + 4);
    for c in base.chars() {
        match c {
            'ä' => spelled.push_str("ae"),
            'ö' => spelled.push_str("oe"),
            'ü' => spelled.push_str("ue"),
            _ => spelled.push(c),
        }
    }
    [
        alnum_only(base.chars()),
        alnum_only(strip_marks(&base)),
        alnum_only(strip_marks(&spelled)),
    ]
}

/// Which characters occur in the word, as bits: a cheap test that rules out most fuzzy
/// candidates.
pub(crate) fn char_mask(word: &str) -> u64 {
    word.chars().fold(0, |m, c| {
        m | 1
            << match c {
                'a'..='z' => c as u32 - 'a' as u32,
                '0'..='9' => 26 + c as u32 - '0' as u32,
                _ => 36 + c as u32 % 27,
            }
    })
}

/// The smallest edit distance (Damerau-Levenshtein, adjacent swaps count once) between q and w
/// or a start of w at most k letters shorter or longer than q, if it is at most k; else None.
#[cfg(test)]
pub(crate) fn fuzzy_prefix(q: &str, w: &str, k: usize) -> Option<usize> {
    fuzzy_prefix_chars(&q.chars().collect::<Vec<_>>(), w, k).map(|(d, _)| d)
}

/// [`fuzzy_prefix`] with the length (in characters) of the start of `w` it matched.
pub(crate) fn fuzzy_prefix_end(q: &str, w: &str, k: usize) -> Option<(usize, usize)> {
    fuzzy_prefix_chars(&q.chars().collect::<Vec<_>>(), w, k)
}

fn fuzzy_prefix_chars(q: &[char], w: &str, k: usize) -> Option<(usize, usize)> {
    let m = q.len();
    let w: Vec<char> = w.chars().take(m + k).collect();
    let n = w.len();
    if n + k < m {
        return None;
    }
    let big = k + 1; // anything above k is just "too far"
    let mut before = vec![big; n + 1];
    let mut prev: Vec<usize> = (0..=n).map(|j| j.min(big)).collect();
    let mut cur = vec![big; n + 1];
    for i in 1..=m {
        cur.fill(big);
        cur[0] = i.min(big);
        let qc = q[i - 1];
        let (lo, hi) = (i.saturating_sub(k).max(1), n.min(i + k));
        for j in lo..=hi {
            let mut v = (prev[j - 1] + usize::from(qc != w[j - 1]))
                .min(prev[j] + 1)
                .min(cur[j - 1] + 1);
            if i > 1 && j > 1 && qc == w[j - 2] && q[i - 2] == w[j - 1] {
                v = v.min(before[j - 2] + 1);
            }
            cur[j] = v.min(big);
        }
        if cur[lo - 1..=hi].iter().all(|&v| v > k) {
            return None; // rows never get better again
        }
        std::mem::swap(&mut before, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    let from = m.saturating_sub(k);
    prev[from..]
        .iter()
        .enumerate()
        .min_by_key(|&(j, &d)| (d, j))
        .map(|(j, &d)| (d, from + j))
        .filter(|&(best, _)| best <= k)
}

// ------------------------------------------------------------------ indexed text

/// Whitespace runs become one space, the ends are trimmed and the text is composed (NFC).
pub(crate) fn tidy(text: &str) -> String {
    text.split(is_space)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .nfc()
        .collect()
}

fn tokens(text: &str) -> Vec<[String; 3]> {
    words(text)
        .map(|(_, w)| forms(w))
        .filter(|t| !t[0].is_empty())
        .collect()
}

/// What the full-text index holds for a text: every form of every word once, each between
/// spaces (" automat automaten "), so a phrase with a space on each side finds a whole word and
/// one with a space in front finds the start of a word. `None` when the text has no words.
pub(crate) fn norm(text: &str) -> Option<String> {
    let toks = tokens(text);
    if toks.is_empty() {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = String::from(" ");
    for f in toks.iter().flatten() {
        if !f.is_empty() && seen.insert(f.as_str()) {
            out.push_str(f);
            out.push(' ');
        }
    }
    Some(out)
}

/// The words of an index entry's `norm`.
pub(crate) fn norm_words(norm: &str) -> impl Iterator<Item = &str> {
    norm.split(' ').filter(|w| !w.is_empty())
}

/// The words joined by spaces, once in each of the three forms (those that differ).
fn phrases(toks: &[[String; 3]]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(3);
    for i in 0..3 {
        let p = toks
            .iter()
            .map(|t| t[i].as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Whether a text may be cut between `chars[i - 1]` and `chars[i]` without splitting what
/// people see as one character: not before a combining mark, a joiner, a variation selector, an
/// emoji modifier or a tag, not after a zero-width joiner, and not inside a pair of regional
/// indicators (a flag). A small part of Unicode's grapheme rules (UAX #29), enough for snippets
/// of slide text.
fn cluster_edge(chars: &[char], i: usize) -> bool {
    if i == 0 || i >= chars.len() {
        return true;
    }
    let (a, b) = (chars[i - 1], chars[i]);
    let extends = |c: char| {
        is_combining_mark(c)
            || matches!(c, '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}'
                | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}'
                | '\u{E0100}'..='\u{E01EF}')
    };
    let regional = |c: char| matches!(c, '\u{1F1E6}'..='\u{1F1FF}');
    if extends(b) || a == '\u{200D}' {
        return false;
    }
    if regional(a) && regional(b) {
        // Flags pair up from the start of the run.
        let run = chars[..i]
            .iter()
            .rev()
            .take_while(|&&c| regional(c))
            .count();
        return run % 2 == 0;
    }
    true
}

// ------------------------------------------------------------------ queries

/// How a vocabulary word matches a query word: (kind, distance), kind 0 the same word, 1 its
/// start, 2 inside a longer word, 3 within a typo or two. Smaller is better.
pub(crate) type How = (u8, usize);
/// For one query word: the vocabulary words it matches, and how.
pub(crate) type Found<'a> = HashMap<&'a str, How>;
/// Every word of the index with its [`char_mask`].
pub(crate) type Vocab = HashMap<Box<str>, u64>;

fn put<'a>(found: &mut Found<'a>, w: &'a str, how: How) {
    if found.get(w).is_none_or(|&had| how < had) {
        found.insert(w, how);
    }
}

/// A parsed query.
#[derive(Debug)]
pub(crate) struct Query {
    /// The ways to spell each word.
    pub words: Vec<Vec<String>>,
    /// The whole query, " a b" (as begun) and " a b " (as written).
    phrases: Vec<(String, String)>,
}

impl Query {
    pub(crate) fn new(q: &str) -> Query {
        let q: String = q.nfc().collect();
        let toks: Vec<[String; 3]> = words(&q)
            .map(|(_, w)| forms(w))
            .filter(|t| !t[0].is_empty())
            .take(MAX_WORDS)
            .collect();
        let mut words = Vec::with_capacity(toks.len());
        for t in &toks {
            let mut ways: Vec<String> = Vec::with_capacity(3);
            for f in t {
                if !f.is_empty() && !ways.contains(f) {
                    ways.push(f.clone());
                }
            }
            words.push(ways);
        }
        let phrases = if toks.is_empty() {
            Vec::new()
        } else {
            phrases(&toks)
        };
        Query {
            words,
            phrases: phrases
                .into_iter()
                .map(|p| (format!(" {p}"), format!(" {p} ")))
                .collect(),
        }
    }

    /// For each query word: the words of the vocabulary it matches, and how.
    pub(crate) fn match_words<'a>(&self, vocab: &'a Vocab) -> Vec<Found<'a>> {
        let mut out = Vec::with_capacity(self.words.len());
        for variants in &self.words {
            let mut found = Found::new();
            for v in variants {
                let vc: Vec<char> = v.chars().collect();
                let n = vc.len();
                if n < 4 {
                    // short words: only the word itself or words starting with it
                    for w in vocab.keys() {
                        if w.starts_with(v.as_str()) {
                            put(&mut found, w, (u8::from(**w != **v), 0));
                        }
                    }
                    continue;
                }
                let k = if n <= 7 { 1 } else { 2 };
                let (vm, head, reach) = (char_mask(v), &vc[..k + 1], 2 * k + 1);
                for (w, &wm) in vocab {
                    if w.contains(v.as_str()) {
                        let how = if **w == **v {
                            0
                        } else if w.starts_with(v.as_str()) {
                            1
                        } else {
                            2
                        };
                        put(&mut found, w, (how, 0));
                        continue;
                    }
                    // cheap tests first: within k edits, at most k of v's letters are missing
                    // from w, w is at most k letters shorter, and one of the first k+1 letters
                    // of v is among the first 2k+1 of w
                    if (vm & !wm).count_ones() as usize <= k
                        && w.chars().count() + k >= n
                        && w.chars().take(reach).any(|c| head.contains(&c))
                        && let Some((d, _)) = fuzzy_prefix_chars(&vc, w, k)
                    {
                        put(&mut found, w, (3, d));
                    }
                }
            }
            out.push(found);
        }
        out
    }

    /// The score of an entry with the words `norm` and the text `text`, or `None` when a query
    /// word matches none of its words. A title gets [`TITLE_BONUS`] on top.
    pub(crate) fn score(
        &self,
        norm: &str,
        text: &str,
        title: bool,
        found: &[Found],
    ) -> Option<i64> {
        let mut hows = Vec::with_capacity(found.len());
        for f in found {
            hows.push(norm_words(norm).filter_map(|w| f.get(w)).min().copied()?);
        }
        let (exact, start) = if self.words.len() == 1 {
            // One word: the phrase as written is the word itself, as begun its start.
            (hows[0].0 == 0, hows[0].0 <= 1)
        } else {
            self.phrase(text)
        };
        let s = if exact {
            SCORE_MAX // the whole query as it stands, word for word
        } else if start {
            90 // the whole query, the last word only begun
        } else if hows.iter().all(|h| h.0 == 0) {
            80
        } else if hows.iter().all(|h| h.0 <= 1) {
            70
        } else {
            let inside = hows.iter().filter(|h| h.0 == 2).count() as i64;
            let typos: i64 = hows.iter().map(|h| h.1 as i64).sum();
            (50 - 3 * inside - 5 * typos).max(20)
        };
        Some(s + if title { TITLE_BONUS } else { 0 })
    }

    /// Whether the text holds the whole query word for word, and whether it holds it with the
    /// last word only begun.
    fn phrase(&self, text: &str) -> (bool, bool) {
        let (mut exact, mut start) = (false, false);
        for t in phrases(&tokens(text)) {
            let t = format!(" {t} ");
            for (begun, whole) in &self.phrases {
                if t.contains(begun.as_str()) {
                    start = true;
                    if t.contains(whole.as_str()) {
                        exact = true;
                    }
                }
            }
        }
        (exact, start)
    }

    /// About [`SNIPPET`] characters of the text around the first word that matched, "…" where
    /// cut, and the words in it that match, as `[start, end)` in UTF-16 code units (what the UI's
    /// strings count).
    pub(crate) fn snippet(text: &str, found: &[Found]) -> (String, Vec<(u32, u32)>) {
        let matches = |w: &str| {
            forms(w)
                .iter()
                .any(|f| !f.is_empty() && found.iter().any(|s| s.contains_key(f.as_str())))
        };
        let chars: Vec<char> = text.chars().collect();
        let len = chars.len();
        let out = if len <= SNIPPET {
            text.to_owned()
        } else {
            let pos = words(text)
                .find(|&(_, w)| matches(w))
                .map_or(0, |(at, _)| at);
            let mut start = pos.saturating_sub(SNIPPET / 3);
            let mut end = len.min(start + SNIPPET);
            start = end.saturating_sub(SNIPPET);
            if start > 0 {
                // do not cut words in half
                if let Some(sp) = (start..pos).find(|&i| chars[i] == ' ') {
                    start = sp + 1;
                }
            }
            if end < len
                && let Some(sp) = (pos..end).rev().find(|&i| chars[i] == ' ')
                && sp > pos
            {
                end = sp;
            }
            // Never inside a character as people see it (an emoji with joiners, a letter
            // with its accents): the cut moves out to the cluster's edge.
            while start > 0 && !cluster_edge(&chars, start) {
                start -= 1;
            }
            while end < len && !cluster_edge(&chars, end) {
                end += 1;
            }
            let mut out = String::with_capacity(4 * (end - start) + 6);
            if start > 0 {
                out.push('…');
            }
            out.extend(&chars[start..end]);
            if end < len {
                out.push('…');
            }
            out
        };
        // Character positions to UTF-16 offsets.
        let mut utf16 = Vec::with_capacity(out.len() + 1);
        let mut at = 0u32;
        for c in out.chars() {
            utf16.push(at);
            at += c.len_utf16() as u32;
        }
        utf16.push(at);
        let marks = words(&out)
            .filter(|&(_, w)| matches(w))
            .map(|(pos, w)| (utf16[pos], utf16[pos + w.chars().count()]))
            .collect();
        (out, marks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The cases of 0.3's search.rs; its expected values came from the Python server.

    #[test]
    fn forms_spell_words_three_ways() {
        assert_eq!(
            forms("Übergänge"),
            ["übergänge", "ubergange", "uebergaenge"]
        );
        assert_eq!(forms("Straße")[0], "strasse");
        assert_eq!(
            forms("U\u{308}BUNG"),
            ["übung", "ubung", "uebung"],
            "decomposed umlaut, upper case"
        );
        let cases = [
            ("ẞIG", ["ssig", "ssig", "ssig"]),
            ("ﬁnal", ["final", "final", "final"]),
            ("İstanbul", ["istanbul", "istanbul", "istanbul"]),
            ("ı", ["ı", "ı", "ı"]),
            ("naïve", ["naïve", "naive", "naive"]),
            ("ᾈδης", ["ἀιδησ", "αιδησ", "αιδησ"]),
            ("ΣΟΦΟΣ", ["σοφοσ", "σοφοσ", "σοφοσ"]),
            ("Ꭰꭰ", ["ᎠᎠ", "ᎠᎠ", "ᎠᎠ"]),
            ("Ⓐb", ["ab", "ab", "ab"]),
            ("x²", ["x2", "x2", "x2"]),
            ("½", ["12", "12", "12"]),
            ("q\u{303}", ["q", "q", "q"]),
            ("Ǆemal", ["džemal", "dzemal", "dzemal"]),
            ("Œuvre", ["œuvre", "œuvre", "œuvre"]),
            ("µm", ["μm", "μm", "μm"]),
            ("Ångström", ["ångström", "angstrom", "angstroem"]),
            ("日本語", ["日本語", "日本語", "日本語"]),
        ];
        for (token, want) in cases {
            assert_eq!(forms(token), want, "{token}");
        }
    }

    #[test]
    fn fuzzy_prefix_allows_typos_and_swaps() {
        assert_eq!(fuzzy_prefix("atomaten", "automaten", 2), Some(1));
        assert_eq!(fuzzy_prefix("atonaten", "automaten", 2), Some(2));
        assert_eq!(
            fuzzy_prefix("autoamt", "automat", 1),
            Some(1),
            "a swap of neighbours is one edit"
        );
        assert_eq!(
            fuzzy_prefix("atomat", "automatentheorie", 1),
            Some(1),
            "a typo at the start of a longer word"
        );
        assert_eq!(fuzzy_prefix("atonat", "automat", 1), None);
        assert_eq!(fuzzy_prefix("abcd", "xyzw", 1), None);
        let cases = [
            ("atomata", "automata", 1, Some(1)),
            ("automta", "automata", 1, Some(1)),
            ("zustande", "zustände", 1, Some(1)),
            ("ubergang", "übergänge", 2, Some(2)),
            ("ab", "abc", 1, Some(0)),
            ("kellerautomat", "kelerautomaten", 2, Some(1)),
            ("abcdefgh", "bacdefhg", 2, Some(2)),
            ("übung", "ubung", 1, Some(1)),
            ("halteproblem", "haltproblem", 2, Some(1)),
        ];
        for (q, w, k, want) in cases {
            assert_eq!(fuzzy_prefix(q, w, k), want, "{q} {w} {k}");
        }
    }

    #[test]
    fn words_as_python_re_finds_them() {
        let cases: [(&str, &[(usize, &str)]); 5] = [
            (
                "foo_bar a-b C++ 3.14",
                &[
                    (0, "foo"),
                    (4, "bar"),
                    (8, "a"),
                    (10, "b"),
                    (12, "C"),
                    (16, "3"),
                    (18, "14"),
                ],
            ),
            (
                "x\u{303}y\u{301} \u{301}z",
                &[(0, "x\u{303}y\u{301}"), (6, "z")],
            ),
            ("Ⓐbc ½x² ١٢٣", &[(1, "bc"), (4, "½x²"), (8, "١٢٣")]),
            (
                "ab\u{300}\u{301}c d\u{200d}e",
                &[(0, "ab\u{300}\u{301}c"), (6, "d"), (8, "e")],
            ),
            ("  a\tb  ", &[(2, "a"), (4, "b")]),
        ];
        for (text, want) in cases {
            assert_eq!(words(text).collect::<Vec<_>>(), want, "{text:?}");
        }
    }

    #[test]
    fn text_is_tidied_and_normed() {
        assert_eq!(
            tidy("  Ein\u{1c}\tWort\u{a0}hier\n"),
            "Ein Wort hier",
            "Python's whitespace"
        );
        assert_eq!(tidy("U\u{308}bung"), "Übung", "composed again");
        assert_eq!(
            norm("Die Straße der Übergänge").as_deref(),
            Some(" die strasse der übergänge ubergange uebergaenge ")
        );
        assert_eq!(norm("  ,;  "), None);
    }

    #[test]
    fn snippets_mark_matches_in_utf16() {
        let norm = norm("Die 𝔸 Größe").unwrap();
        let vocab: Vocab = norm_words(&norm)
            .map(|w| (Box::from(w), char_mask(w)))
            .collect();
        let q = Query::new("groesse");
        let found = q.match_words(&vocab);
        let (s, marks) = Query::snippet("Die 𝔸 Größe", &found);
        assert_eq!(s, "Die 𝔸 Größe");
        // 𝔸 is two UTF-16 units: "Die " 4, "𝔸" 2, " " 1.
        assert_eq!(marks, [(7, 12)]);
    }
}
