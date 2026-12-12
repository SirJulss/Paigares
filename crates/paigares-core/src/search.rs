//! Full-text search over the notebooks: titles, the client's per-page index of recognised handwriting
//! (page["index"]) and the text lines of imported PDF pages (page["bgIndex"]).
//!
//! Forgiving on purpose. Umlauts may be typed as they are, without the dots or spelled out (Übergänge,
//! ubergange, uebergaenge), and the small models that read the handwriting are often a letter or two off
//! ("Atonaten" for "Automaten"), so a query word of four letters or more also finds words, or the start of
//! words, within one edit (two from eight letters on). Words of four letters or more are also found inside
//! longer words (German compounds: "automat" in "Kellerautomat").
//!
//! Only the store knows where the files are; this module turns pages into index entries and runs queries.
//!
//! Same results as the Python server (server/search.py) this replaces. Text is counted in characters, as
//! Python's strings are, and letters, spaces and case folding follow Python's rules, not Rust's.

use std::collections::{HashMap, HashSet};
use std::iter;
use std::sync::Arc;

use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::{canonical_combining_class, is_combining_mark};

/// How many hits a search returns unless the caller asks for another number.
pub const DEFAULT_LIMIT: usize = 200;
const MAX_WORDS: usize = 12;
const SNIPPET: usize = 120;
const TITLE_BONUS: i64 = 5;

// ------------------------------------------------------------------ characters as Python sees them

/// A letter or digit as Python's `re` sees it (`[^\W_]`, the same as str.isalnum): Rust's alphabetic also
/// counts combining marks and circled letters, which Python leaves out.
fn is_alnum(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    (c.is_alphabetic() || c.is_numeric())
        && !is_combining_mark(c)
        && !matches!(c, '\u{24B6}'..='\u{24E9}' | '\u{1F130}'..='\u{1F149}' | '\u{1F150}'..='\u{1F169}'
                        | '\u{1F170}'..='\u{1F189}')
}

/// Combining accents that may follow the letters of a word: Python's `re` does not count them as letters.
fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}'
                | '\u{FE20}'..='\u{FE2F}')
}

/// Whitespace as Python's str.split() sees it: Rust's, and the ASCII separators \x1c to \x1f.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python's str.casefold for one character (full case folding, so ß is ss). Rust has no case folding,
/// but lower case, then upper case, then lower case again comes to the same, except that the dotless i
/// stays as it is and Cherokee folds to upper case. Checked against Python for every character of
/// Unicode 15.1.
fn casefold(c: char, out: &mut String) {
    match c {
        _ if c.is_ascii() => out.push(c.to_ascii_lowercase()),
        'ı' => out.push(c),
        '\u{13A0}'..='\u{13F5}' | '\u{13F8}'..='\u{13FD}' | '\u{AB70}'..='\u{ABBF}' => out.extend(c.to_uppercase()),
        _ => out.extend(c.to_lowercase().flat_map(char::to_uppercase).flat_map(char::to_lowercase)),
    }
}

/// The words of a text, each with the position (in characters) of its first character. A word: letters
/// and digits, with any combining accents that follow them.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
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

/// One word three ways: as written (NFKC, case-folded, so ß is ss), without accents (Übergänge:
/// ubergange) and with the umlauts spelled out (uebergaenge).
pub fn forms(token: &str) -> [String; 3] {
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
    [alnum_only(base.chars()), alnum_only(strip_marks(&base)), alnum_only(strip_marks(&spelled))]
}

/// Which characters occur in the word, as bits: a cheap test that rules out most fuzzy candidates.
fn char_mask(word: &str) -> u64 {
    word.chars().fold(0, |m, c| {
        m | 1 << match c {
            'a'..='z' => c as u32 - 'a' as u32,
            '0'..='9' => 26 + c as u32 - '0' as u32,
            _ => 36 + c as u32 % 27,
        }
    })
}

/// The smallest edit distance (Damerau-Levenshtein, adjacent swaps count once) between q and w or a
/// start of w at most k letters shorter or longer than q, if it is at most k; else None.
pub fn fuzzy_prefix(q: &str, w: &str, k: usize) -> Option<usize> {
    fuzzy_prefix_chars(&q.chars().collect::<Vec<_>>(), w, k)
}

fn fuzzy_prefix_chars(q: &[char], w: &str, k: usize) -> Option<usize> {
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
            let mut v = (prev[j - 1] + usize::from(qc != w[j - 1])).min(prev[j] + 1).min(cur[j - 1] + 1);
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
    prev[m.saturating_sub(k)..].iter().copied().min().filter(|&best| best <= k)
}

// ------------------------------------------------------------------ the index

/// One searchable piece of text: a title, a recognised piece of handwriting, a line of a PDF page.
#[derive(Debug)]
struct Entry {
    kind: &'static str,
    text: String,
    bb: Option<Value>,
    words: Vec<Arc<str>>, // every form of every word, each once
    phrases: Vec<String>,
}

/// The words joined by spaces, once in each of the three forms (those that differ).
fn phrases(toks: &[[String; 3]]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(3);
    for i in 0..3 {
        let p = toks.iter().map(|t| t[i].as_str()).collect::<Vec<_>>().join(" ");
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn make_entry(kind: &'static str, text: Option<&str>, bb: Option<&Value>) -> Option<Entry> {
    let text: String = text?.split(is_space).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ").nfc().collect();
    let toks: Vec<[String; 3]> = words(&text).map(|(_, w)| forms(w)).filter(|t| !t[0].is_empty()).collect();
    if toks.is_empty() {
        return None;
    }
    let mut seen = HashSet::new();
    let words = toks.iter().flatten().filter(|f| !f.is_empty() && seen.insert(f.as_str()));
    let words = words.map(|f| Arc::from(f.as_str())).collect();
    let phrases = phrases(&toks);
    Some(Entry { kind, text, bb: bb.filter(|bb| is_box(bb)).cloned(), words, phrases })
}

/// A box is four numbers; anything else is left out of the hit.
fn is_box(bb: &Value) -> bool {
    matches!(bb, Value::Array(a) if a.len() == 4 && a.iter().all(Value::is_number))
}

type Vocab = HashMap<Arc<str>, u64>; // word -> char_mask(word)

/// The entries of one page (or of a notebook's title) and the words in them, kept in memory so that
/// a search does not read and parse the page files again.
#[derive(Debug, Default)]
pub struct Indexed {
    entries: Vec<Entry>,
    vocab: Vocab,
}

impl Indexed {
    fn new(mut entries: Vec<Entry>) -> Indexed {
        let mut vocab = Vocab::new();
        for e in &mut entries {
            for w in &mut e.words {
                // a word repeated on the page is kept once and shared
                match vocab.get_key_value(&**w) {
                    Some((known, _)) => *w = known.clone(),
                    None => {
                        vocab.insert(w.clone(), char_mask(w));
                    }
                }
            }
        }
        Indexed { entries, vocab }
    }
}

/// The page's own title, then its handwriting, then the lines of the PDF page behind it.
pub fn index_page(page: &Value) -> Indexed {
    let Some(page) = page.as_object() else {
        return Indexed::default();
    };
    let mut out: Vec<Entry> = make_entry("title", page.get("title").and_then(Value::as_str), None).into_iter().collect();
    for (key, kind) in [("index", "hand"), ("bgIndex", "pdf")] {
        if let Some(Value::Array(items)) = page.get(key) {
            let items = items.iter().filter_map(Value::as_object);
            out.extend(items.filter_map(|it| make_entry(kind, it.get("t").and_then(Value::as_str), it.get("bb"))));
        }
    }
    Indexed::new(out)
}

/// A notebook's title, searched like the pages.
pub fn index_title(title: Option<&str>) -> Indexed {
    Indexed::new(make_entry("title", title, None).into_iter().collect())
}

// ------------------------------------------------------------------ queries

/// How a vocabulary word matches a query word: (kind, distance), kind 0 the same word, 1 its start,
/// 2 inside a longer word, 3 within a typo or two. Smaller is better.
type How = (u8, usize);
type Found<'a> = HashMap<&'a str, How>;

fn put<'a>(found: &mut Found<'a>, w: &'a str, how: How) {
    if found.get(w).is_none_or(|&had| how < had) {
        found.insert(w, how);
    }
}

struct Query {
    words: Vec<Vec<String>>,        // the ways to spell each word
    phrases: Vec<(String, String)>, // the whole query, " a b" (as begun) and " a b " (as written)
}

impl Query {
    fn new(q: &str) -> Query {
        let q: String = q.nfc().collect();
        let toks: Vec<[String; 3]> = words(&q).map(|(_, w)| forms(w)).filter(|t| !t[0].is_empty()).take(MAX_WORDS).collect();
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
        let phrases = if toks.is_empty() { Vec::new() } else { phrases(&toks) };
        Query { words, phrases: phrases.into_iter().map(|p| (format!(" {p}"), format!(" {p} "))).collect() }
    }

    /// For each query word: the words of the vocabulary it matches, and how.
    fn match_words<'a>(&self, vocab: &'a Vocab) -> Vec<Found<'a>> {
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
                        let how = if **w == **v { 0 } else if w.starts_with(v.as_str()) { 1 } else { 2 };
                        put(&mut found, w, (how, 0));
                        continue;
                    }
                    // cheap tests first: within k edits, at most k of v's letters are missing from w, w is
                    // at most k letters shorter, and one of the first k+1 letters of v is among the first
                    // 2k+1 of w
                    if (vm & !wm).count_ones() as usize <= k
                        && w.chars().count() + k >= n
                        && w.chars().take(reach).any(|c| head.contains(&c))
                        && let Some(d) = fuzzy_prefix_chars(&vc, w, k)
                    {
                        put(&mut found, w, (3, d));
                    }
                }
            }
            out.push(found);
        }
        out
    }

    fn score(&self, e: &Entry, found: &[Found]) -> Option<i64> {
        let mut hows = Vec::with_capacity(found.len());
        for f in found {
            hows.push(*e.words.iter().filter_map(|w| f.get(&**w)).min()?);
        }
        let (mut exact, mut start) = (false, false);
        for t in &e.phrases {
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
        let s = if exact {
            100 // the whole query as it stands, word for word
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
        Some(s + if e.kind == "title" { TITLE_BONUS } else { 0 })
    }

    /// About SNIPPET characters of the text around the first word that matched, … where cut.
    fn snippet(e: &Entry, found: &[Found]) -> String {
        let text: Vec<char> = e.text.chars().collect();
        let len = text.len();
        if len <= SNIPPET {
            return e.text.clone();
        }
        let matches = |w: &str| forms(w).iter().any(|f| !f.is_empty() && found.iter().any(|s| s.contains_key(f.as_str())));
        let pos = words(&e.text).find(|&(_, w)| matches(w)).map_or(0, |(at, _)| at);
        let mut start = pos.saturating_sub(SNIPPET / 3);
        let mut end = len.min(start + SNIPPET);
        start = end.saturating_sub(SNIPPET);
        if start > 0 {
            // do not cut words in half
            if let Some(sp) = (start..pos).find(|&i| text[i] == ' ') {
                start = sp + 1;
            }
        }
        if end < len
            && let Some(sp) = (pos..end).rev().find(|&i| text[i] == ' ')
            && sp > pos
        {
            end = sp;
        }
        let mut out = String::with_capacity(4 * (end - start) + 6);
        if start > 0 {
            out.push('…');
        }
        out.extend(&text[start..end]);
        if end < len {
            out.push('…');
        }
        out
    }
}

// ------------------------------------------------------------------ running a search

/// What the store hands over per notebook: slug, title, modified and the indexed pages in order, as
/// (page position, page id, index).
#[derive(Debug, Clone)]
pub struct Book {
    pub slug: String,
    pub title: String,
    pub modified: String,
    pub title_index: Arc<Indexed>,
    pub pages: Vec<(usize, String, Arc<Indexed>)>,
}

/// All words of all pages, merged once. Kept while the pages' Indexed values stay the same (the store
/// makes new ones only for changed page files), so typing a query does not merge them again each time.
/// It holds on to the indexes it was made from, so a new index can never pass for an old one that
/// happened to live at the same address.
#[derive(Debug, Default)]
pub struct VocabCache {
    kept: Vec<(Vec<Arc<Indexed>>, Arc<Vocab>)>,
}

impl VocabCache {
    pub fn new() -> VocabCache {
        VocabCache::default()
    }

    fn merged(&mut self, books: &[Book]) -> Arc<Vocab> {
        let key: Vec<Arc<Indexed>> =
            books.iter().flat_map(|b| iter::once(&b.title_index).chain(b.pages.iter().map(|p| &p.2))).cloned().collect();
        let same = |k: &[Arc<Indexed>]| k.len() == key.len() && k.iter().zip(&key).all(|(a, b)| Arc::ptr_eq(a, b));
        if let Some((_, vocab)) = self.kept.iter().find(|(k, _)| same(k)) {
            return vocab.clone();
        }
        let mut vocab = Vocab::with_capacity(key.iter().map(|ix| ix.vocab.len()).max().unwrap_or(0));
        for ix in &key {
            vocab.extend(ix.vocab.iter().map(|(w, &m)| (w.clone(), m)));
        }
        let vocab = Arc::new(vocab);
        if self.kept.len() >= 4 {
            self.kept.clear();
        }
        self.kept.push((key, vocab.clone()));
        vocab
    }
}

/// Whether none of the words found for a query word is in the index (looks up the smaller in the larger).
fn disjoint(found: &Found, vocab: &Vocab) -> bool {
    if found.len() <= vocab.len() {
        !found.keys().any(|w| vocab.contains_key(*w))
    } else {
        !vocab.keys().any(|w| found.contains_key(&**w))
    }
}

struct Hit<'a> {
    key: (i64, usize, i64, usize), // (-score, notebook rank, page position or -1 for the title, entry)
    book: &'a Book,
    page: Option<(usize, &'a str)>,
    entry: &'a Entry,
}

/// Hits sorted by score, then by notebook (most recently changed first), then by page order. Each hit is
/// {slug, notebook, page, pageId, kind, text, bb, score}; page and pageId are null for a notebook's title.
pub fn run(q: &str, books: &[Book], limit: usize, cache: &mut VocabCache) -> Vec<Value> {
    let query = Query::new(q);
    if query.words.is_empty() {
        return Vec::new();
    }
    let vocab = cache.merged(books);
    let found = query.match_words(&vocab);
    let Some(rarest) = found.iter().min_by_key(|f| f.len()).filter(|f| !f.is_empty()) else {
        return Vec::new(); // a word found nowhere
    };
    let mut books: Vec<&Book> = books.iter().collect();
    books.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.slug.cmp(&b.slug)));
    let mut hits = Vec::new();
    for (rank, b) in books.into_iter().enumerate() {
        let title = iter::once((None, &b.title_index));
        for (page, ix) in title.chain(b.pages.iter().map(|(i, pid, ix)| (Some((*i, pid.as_str())), ix))) {
            if found.iter().any(|f| disjoint(f, &ix.vocab)) {
                continue;
            }
            for (n, e) in ix.entries.iter().enumerate() {
                if !e.words.iter().any(|w| rarest.contains_key(&**w)) {
                    continue;
                }
                if let Some(s) = query.score(e, &found) {
                    let at = page.map_or(-1, |(i, _)| i as i64);
                    hits.push(Hit { key: (-s, rank, at, n), book: b, page, entry: e });
                }
            }
        }
    }
    hits.sort_by_key(|h| h.key);
    hits.truncate(limit);
    hits.into_iter()
        .map(|h| {
            json!({"slug": h.book.slug, "notebook": h.book.title, "page": h.page.map(|p| p.0),
                   "pageId": h.page.map(|p| p.1), "kind": h.entry.kind, "text": Query::snippet(h.entry, &found),
                   "bb": h.entry.bb, "score": -h.key.0})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values come from server/search.py run on the same input.

    fn book(slug: &str, title: &str, modified: &str, pages: Value) -> Book {
        let pages = pages.as_array().unwrap().iter().enumerate();
        Book {
            slug: slug.into(),
            title: title.into(),
            modified: modified.into(),
            title_index: Arc::new(index_title(Some(title))),
            pages: pages.map(|(i, p)| (i, p["id"].as_str().unwrap().into(), Arc::new(index_page(p)))).collect(),
        }
    }

    fn find(q: &str, books: &[&Book]) -> Vec<Value> {
        let books: Vec<Book> = books.iter().map(|&b| b.clone()).collect();
        run(q, &books, DEFAULT_LIMIT, &mut VocabCache::new())
    }

    fn texts(hits: &[Value]) -> Vec<&str> {
        hits.iter().map(|h| h["text"].as_str().unwrap()).collect()
    }

    fn theory() -> Book {
        book("theoretische-informatik", "Theoretische Informatik", "2026-12-12T10:00:00+0100", json!([
            {"id": "p1", "title": "Endliche Automaten", "index": [
                {"t": "Ein endlicher Automat hat Zustände", "bb": [10, 20, 300, 40]},
                {"t": "Übergänge zwischen Zuständen", "bb": [10, 50, 300, 70]}]},
            {"id": "p2", "index": [{"t": "Kellerautomaten erkennen kontextfreie Sprachen", "bb": null},
                                   {"t": "Die Straße", "bb": [1, 2, 3]}],
             "bgIndex": [{"t": "Satz 3.1: Jede reguläre Sprache ist kontextfrei.", "bb": [0, 0, 595, 20]}]},
            {"id": "p3", "index": [{"t": "Atonaten mit Ausgabe", "bb": [5, 5, 50, 15]}, "broken", {"t": 5}]},
        ]))
    }

    fn algebra() -> Book {
        book("lineare-algebra", "Lineare Algebra", "2026-12-12T10:00:01+0100",
             json!([{"id": "q1", "index": [{"t": "Automaten auch hier", "bb": [1, 1, 2, 2]}]}]))
    }

    #[test]
    fn forms_spell_words_three_ways() {
        assert_eq!(forms("Übergänge"), ["übergänge", "ubergange", "uebergaenge"]);
        assert_eq!(forms("Straße")[0], "strasse");
        assert_eq!(forms("U\u{308}BUNG"), ["übung", "ubung", "uebung"], "decomposed umlaut, upper case");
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
        assert_eq!(fuzzy_prefix("autoamt", "automat", 1), Some(1), "a swap of neighbours is one edit");
        assert_eq!(fuzzy_prefix("atomat", "automatentheorie", 1), Some(1), "a typo at the start of a longer word");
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
            ("foo_bar a-b C++ 3.14", &[(0, "foo"), (4, "bar"), (8, "a"), (10, "b"), (12, "C"), (16, "3"), (18, "14")]),
            ("x\u{303}y\u{301} \u{301}z", &[(0, "x\u{303}y\u{301}"), (6, "z")]),
            ("Ⓐbc ½x² ١٢٣", &[(1, "bc"), (4, "½x²"), (8, "١٢٣")]),
            ("ab\u{300}\u{301}c d\u{200d}e", &[(0, "ab\u{300}\u{301}c"), (6, "d"), (8, "e")]),
            ("  a\tb  ", &[(2, "a"), (4, "b")]),
        ];
        for (text, want) in cases {
            assert_eq!(words(text).collect::<Vec<_>>(), want, "{text:?}");
        }
    }

    #[test]
    fn search_finds_umlauts_typos_and_compounds() {
        let (ti, la) = (theory(), algebra());
        let hits = find("Zustände", &[&ti]);
        assert_eq!(hits[0], json!({"slug": "theoretische-informatik", "notebook": "Theoretische Informatik", "page": 0,
                                   "pageId": "p1", "kind": "hand", "text": "Ein endlicher Automat hat Zustände",
                                   "bb": [10, 20, 300, 40], "score": 100}));
        let want = ["Ein endlicher Automat hat Zustände", "Übergänge zwischen Zuständen"];
        assert_eq!(texts(&hits), want, "Zuständen: Zustände is its start");
        assert_eq!(hits[1]["score"], 90);

        assert_eq!(texts(&find("Kellerauto", &[&ti])), ["Kellerautomaten erkennen kontextfreie Sprachen"]);
        for q in ["ubergange", "uebergaenge", "ÜBERGÄNGE", "Ubergänge"] {
            assert_eq!(texts(&find(q, &[&ti])), ["Übergänge zwischen Zuständen"], "{q}");
        }
        let hits = find("strasse", &[&ti]);
        assert_eq!(texts(&hits), ["Die Straße"]);
        assert_eq!(hits[0]["bb"], Value::Null, "a malformed box is left out");

        let hits = find("Atomaten", &[&ti]);
        assert_eq!(texts(&hits), ["Endliche Automaten", "Atonaten mit Ausgabe"], "a typo in the query");
        assert_eq!((hits[0]["score"].as_i64(), hits[1]["score"].as_i64()), (Some(50), Some(45)));
        let hits = find("Atonaten", &[&ti]);
        assert_eq!(texts(&hits), ["Atonaten mit Ausgabe", "Endliche Automaten"], "the exact one first, then the right one");
        let hits = find("Automaten", &[&ti]);
        assert!(texts(&hits).contains(&"Atonaten mit Ausgabe"), "and the misread handwriting is found");

        let hits = find("endlicher Automat", &[&ti]);
        assert_eq!(hits[0]["text"], "Ein endlicher Automat hat Zustände");
        let rev = find("Automat endlicher", &[&ti]);
        assert_eq!(rev[0]["text"], "Ein endlicher Automat hat Zustände", "words in another order");
        let scores = (hits[0]["score"].as_i64(), rev[0]["score"].as_i64());
        assert_eq!(scores, (Some(100), Some(80)), "the phrase as written scores higher");
        assert_eq!(find("endlicher Fahrrad", &[&ti]), Vec::<Value>::new(), "every word must match");

        let old = book("old-and-searched", "Old", "", json!([{"id": "p1", "index": [{"t": "Pumpinglemma"}]}]));
        let all = [&ti, &la, &old];
        let hits = find("Theoretische", &all);
        assert_eq!(hits, [json!({"slug": "theoretische-informatik", "notebook": "Theoretische Informatik", "page": null,
                                 "pageId": null, "kind": "title", "text": "Theoretische Informatik", "bb": null, "score": 105})]);

        let hits = find("kontextfrei", &[&ti]);
        let got: Vec<_> = hits.iter().map(|h| (h["kind"].as_str(), h["page"].as_u64(), h["pageId"].as_str())).collect();
        assert_eq!(got, [(Some("pdf"), Some(1), Some("p2")), (Some("hand"), Some(1), Some("p2"))]);
        assert_eq!(hits[0]["bb"], json!([0, 0, 595, 20]));
        let scores = (hits[0]["score"].as_i64(), hits[1]["score"].as_i64());
        assert_eq!(scores, (Some(100), Some(90)), "the whole word before the start of a word");

        let hits = find("Automaten", &[&ti]);
        let scores: Vec<i64> = hits.iter().map(|h| h["score"].as_i64().unwrap()).collect();
        assert_eq!(scores, [105, 47, 40, 40]);
        let first = (hits[0]["kind"].as_str(), hits[0]["text"].as_str());
        assert_eq!(first, (Some("title"), Some("Endliche Automaten")), "an exact title first");
        assert_eq!(hits.last().unwrap()["text"], "Atonaten mit Ausgabe", "the typo last");

        let slugs = |hits: Vec<Value>| hits.iter().map(|h| h["slug"].as_str().unwrap().to_owned()).collect::<HashSet<_>>();
        assert_eq!(slugs(find("Automaten", &[&la])), HashSet::from(["lineare-algebra".to_owned()]));
        let both = HashSet::from(["theoretische-informatik".to_owned(), "lineare-algebra".to_owned()]);
        assert!(slugs(find("Automaten", &all)).is_superset(&both));
        assert_eq!(find("", &all), Vec::<Value>::new());
        let hits = find("pumping", &all);
        let got: Vec<_> = hits.iter().map(|h| (h["slug"].as_str(), h["pageId"].as_str())).collect();
        assert_eq!(got, [(Some("old-and-searched"), Some("p1"))]);
        assert_eq!(find("  ,;  ", &all), Vec::<Value>::new());
    }

    #[test]
    fn search_order_and_freshness() {
        let a = book("frisch-a", "Frisch A", "2030-01-01T00:00:00+0000", json!([
            {"id": "p1", "index": [{"t": "Quarkteilchen eins"}]},
            {"id": "p2", "index": [{"t": "Quarkteilchen zwei"}]}]));
        let b = book("frisch-b", "Frisch B", "2020-01-01T00:00:00+0000",
                     json!([{"id": "p1", "index": [{"t": "Quarkteilchen drei"}]}]));
        let mut cache = VocabCache::new();
        let books = [b.clone(), a.clone()];
        let hits = run("Quarkteilchen", &books, DEFAULT_LIMIT, &mut cache);
        let got: Vec<_> = hits.iter().map(|h| (h["slug"].as_str().unwrap(), h["page"].as_u64().unwrap())).collect();
        let want = [("frisch-a", 0), ("frisch-a", 1), ("frisch-b", 0)];
        assert_eq!(got, want, "same score: the notebook changed last first, then page order");

        // the page order changes and p1 gets a long text: the store hands over a new index for it
        let long = format!("{}Neutrinomasse gemessen {}", "Vorspann ".repeat(30), "Nachspann ".repeat(30));
        let mut a2 = a.clone();
        let p1 = Arc::new(index_page(&json!({"index": [{"t": long}]})));
        a2.pages = vec![(0, "p2".into(), a.pages[1].2.clone()), (1, "p1".into(), p1)];
        let books = [b.clone(), a2];
        let hits = run("Quarkteilchen", &books[1..], DEFAULT_LIMIT, &mut cache);
        assert_eq!(texts(&hits), ["Quarkteilchen zwei"], "a changed page is searched anew");
        let hit = &run("Neutrinomasse", &books[1..], DEFAULT_LIMIT, &mut cache)[0];
        assert_eq!((hit["page"].as_u64(), hit["pageId"].as_str()), (Some(1), Some("p1")), "the new page order");
        let text = hit["text"].as_str().unwrap();
        let want = format!("…{}Neutrinomasse gemessen {}…", "Vorspann ".repeat(4), ["Nachspann"; 5].join(" "));
        assert_eq!(text, want);
        assert!(text.chars().count() <= 125);
        let everywhere = run("Quarkteilchen drei", &books, DEFAULT_LIMIT, &mut cache);
        assert_eq!(everywhere, run("Quarkteilchen drei", &books[..1], DEFAULT_LIMIT, &mut cache));
    }

    #[test]
    fn umlauts_and_typos_from_earlier_checks() {
        let z = book("z", "Z", "", json!([{"id": "x", "index": [{"t": "Zustände und Übergänge"}]}]));
        let queries = [("Ubergang", 90), ("Uebergang", 45), ("ubergange", 100), ("zustande", 100), ("Zustände und", 100),
                       ("und Zust", 70)];
        for (q, score) in queries {
            let hits = find(q, &[&z]);
            assert_eq!(texts(&hits), ["Zustände und Übergänge"], "{q}");
            assert_eq!(hits[0]["score"], score, "{q}");
        }
        let aut = book("a", "A", "", json!([{"id": "x", "index": [{"t": "automata"}]}]));
        for q in ["atomata", "automta"] {
            let hits = find(q, &[&aut]);
            assert_eq!(texts(&hits), ["automata"], "{q}");
            assert_eq!(hits[0]["score"], 45, "{q}");
        }
    }

    #[test]
    fn text_is_tidied_and_odd_pages_give_nothing() {
        let page = json!({"id": "x", "index": [{"t": "  Ein\u{1c}\tWort\u{a0}hier\n", "bb": [1.5, 2, 3, 4]},
                                               {"t": "U\u{308}bung macht den Meister"}]});
        let b = Book { title_index: Arc::new(index_title(None)), ..book("s", "S", "", json!([page])) };
        assert_eq!(find("wort", &[&b]), [json!({"slug": "s", "notebook": "S", "page": 0, "pageId": "x", "kind": "hand",
                                                "text": "Ein Wort hier", "bb": [1.5, 2, 3, 4], "score": 100})]);
        assert_eq!(texts(&find("übung", &[&b])), ["Übung macht den Meister"], "composed again");
        assert_eq!(run("ein wort hier", &[b], 0, &mut VocabCache::new()), Vec::<Value>::new(), "limit 0");
        assert!(index_page(&json!(["x"])).entries.is_empty());
        assert!(index_page(&json!({"title": 5, "index": "x"})).entries.is_empty());
        assert!(index_title(None).entries.is_empty());
    }

    #[test]
    fn snippets_cut_between_words() {
        let words = |p: &str| (0..40).map(|i| format!("{p}{i}")).collect::<Vec<_>>().join(" ");
        let long = format!("{} Zielwort {}", words("wort"), words("rest"));
        let b = book("s", "S", "", json!([{"id": "x", "index": [{"t": long}]}]));
        let want = "…wort35 wort36 wort37 wort38 wort39 Zielwort rest0 rest1 rest2 rest3 rest4 rest5 rest6 rest7 rest8 rest9 rest10…";
        assert_eq!(texts(&find("zielwort", &[&b])), [want]);
        let b = book("s", "S", "", json!([{"id": "x", "index": [{"t": "Größenänderung ".repeat(20)}]}]));
        assert_eq!(texts(&find("groessen", &[&b])), [format!("{}…", ["Größenänderung"; 8].join(" "))]);
    }

    #[test]
    fn limit_keeps_the_best() {
        let ti = theory();
        let all = run("Automaten", std::slice::from_ref(&ti), DEFAULT_LIMIT, &mut VocabCache::new());
        assert_eq!(run("Automaten", &[ti], 2, &mut VocabCache::new()), all[..2]);
    }

    #[test]
    fn vocab_cache_is_kept_while_the_indexes_stay_the_same() {
        let (ti, la) = (theory(), algebra());
        let mut cache = VocabCache::new();
        let first = cache.merged(&[ti.clone(), la.clone()]);
        assert!(Arc::ptr_eq(&first, &cache.merged(&[ti.clone(), la.clone()])));
        assert!(!Arc::ptr_eq(&first, &cache.merged(&[la.clone(), ti.clone()])), "the order is part of the key");
        let mut changed = ti.clone();
        changed.pages[0].2 = Arc::new(index_page(&json!({"index": [{"t": "Neu"}]})));
        let again = cache.merged(&[changed, la.clone()]);
        assert!(again.contains_key("neu") && !again.contains_key("endliche"));
        assert_eq!(cache.kept.len(), 3);
        cache.merged(std::slice::from_ref(&la));
        cache.merged(std::slice::from_ref(&ti));
        assert_eq!(cache.kept.len(), 1, "full: cleared before the fifth");
    }
}
