"""Full-text search over the notebooks: titles, the client's per-page index of recognised handwriting
(page["index"]) and the text lines of imported PDF pages (page["bgIndex"]).

Forgiving on purpose. Umlauts may be typed as they are, without the dots or spelled out (Übergänge,
ubergange, uebergaenge), and the small models that read the handwriting are often a letter or two off
("Atonaten" for "Automaten"), so a query word of four letters or more also finds words, or the start of
words, within one edit (two from eight letters on). Words of four letters or more are also found inside
longer words (German compounds: "automat" in "Kellerautomat").

Only the store knows where the files are; this module turns pages into index entries and runs queries."""
from __future__ import annotations

import functools
import heapq
import re
import unicodedata

# A word: letters and digits, with any combining accents that follow them.
WORD_RE = re.compile(r"[^\W_](?:[^\W_]|[̀-ͯ᪰-᫿᷀-᷿⃐-⃿︠-︯])*")
NONWORD_RE = re.compile(r"[\W_]+")
SPELLED_OUT = str.maketrans({"ä": "ae", "ö": "oe", "ü": "ue"})
MAX_WORDS = 12
SNIPPET = 120
TITLE_BONUS = 5
_BIT = {c: i for i, c in enumerate("abcdefghijklmnopqrstuvwxyz0123456789")}


def _strip_marks(s: str) -> str:
    return "".join(c for c in unicodedata.normalize("NFKD", s) if not unicodedata.combining(c))


@functools.lru_cache(maxsize=200_000)
def forms(token: str) -> tuple[str, str, str]:
    """One word three ways: as written (NFKC, case-folded, so ß is ss), without accents (Übergänge:
    ubergange) and with the umlauts spelled out (uebergaenge)."""
    base = unicodedata.normalize("NFKC", token).casefold()
    return (NONWORD_RE.sub("", base), NONWORD_RE.sub("", _strip_marks(base)),
            NONWORD_RE.sub("", _strip_marks(base.translate(SPELLED_OUT))))


@functools.lru_cache(maxsize=200_000)
def char_mask(word: str) -> int:
    """Which characters occur in the word, as bits: a cheap test that rules out most fuzzy candidates."""
    m = 0
    for c in word:
        m |= 1 << _BIT.get(c, 36 + ord(c) % 27)
    return m


def fuzzy_prefix(q: str, w: str, k: int) -> int | None:
    """The smallest edit distance (Damerau-Levenshtein, adjacent swaps count once) between q and w or a
    start of w at most k letters shorter or longer than q, if it is at most k; else None."""
    m = len(q)
    w = w[:m + k]
    n = len(w)
    if n < m - k:
        return None
    big = k + 1  # anything above k is just "too far"
    before, prev = None, [j if j <= k else big for j in range(n + 1)]
    for i in range(1, m + 1):
        cur = [i if i <= k else big] + [big] * n
        qc = q[i - 1]
        lo, hi = max(1, i - k), min(n, i + k)
        for j in range(lo, hi + 1):
            v = prev[j - 1] + (qc != w[j - 1])
            if prev[j] + 1 < v:
                v = prev[j] + 1
            if cur[j - 1] + 1 < v:
                v = cur[j - 1] + 1
            if i > 1 and j > 1 and qc == w[j - 2] and q[i - 2] == w[j - 1] and before[j - 2] + 1 < v:
                v = before[j - 2] + 1
            cur[j] = v if v < big else big
        if min(cur[max(0, lo - 1):hi + 1]) > k:  # rows never get better again
            return None
        before, prev = prev, cur
    best = min(prev[max(0, m - k):])
    return best if best <= k else None


class Entry:
    """One searchable piece of text: a title, a recognised piece of handwriting, a line of a PDF page."""
    __slots__ = ("kind", "text", "bb", "words", "phrases")

    def __init__(self, kind: str, text: str, bb, words: frozenset, phrases: tuple):
        self.kind, self.text, self.bb, self.words, self.phrases = kind, text, bb, words, phrases


def make_entry(kind: str, text, bb=None) -> Entry | None:
    if not isinstance(text, str):
        return None
    text = unicodedata.normalize("NFC", " ".join(text.split()))
    toks = [forms(m.group()) for m in WORD_RE.finditer(text)]
    toks = [t for t in toks if t[0]]
    if not toks:
        return None
    words = frozenset(f for t in toks for f in t if f)
    phrases = tuple(dict.fromkeys(" ".join(t[i] for t in toks) for i in range(3)))
    return Entry(kind, text, _box(bb), words, phrases)


def _box(bb):
    if isinstance(bb, list) and len(bb) == 4 and all(isinstance(x, (int, float)) and not isinstance(x, bool) for x in bb):
        return bb
    return None


class Indexed:
    """The entries of one page (or of a notebook's title) and the words in them, kept in memory so that
    a search does not read and parse the page files again."""
    __slots__ = ("entries", "vocab", "words")

    def __init__(self, entries: list[Entry]):
        self.entries = entries
        self.vocab = {}  # word -> char_mask(word)
        for e in entries:
            for w in e.words:
                if w not in self.vocab:
                    self.vocab[w] = char_mask(w)
        self.words = frozenset(self.vocab)


def index_page(page) -> Indexed:
    """The page's own title, then its handwriting, then the lines of the PDF page behind it."""
    if not isinstance(page, dict):
        return Indexed([])
    out = [make_entry("title", page.get("title"))]
    for key, kind in (("index", "hand"), ("bgIndex", "pdf")):
        items = page.get(key)
        if isinstance(items, list):
            out += [make_entry(kind, it.get("t"), it.get("bb")) for it in items if isinstance(it, dict)]
    return Indexed([e for e in out if e is not None])


def index_title(title) -> Indexed:
    e = make_entry("title", title)
    return Indexed([e] if e else [])


class Query:
    def __init__(self, q: str):
        toks = [forms(m.group()) for m in WORD_RE.finditer(unicodedata.normalize("NFC", q or ""))]
        toks = [t for t in toks if t[0]][:MAX_WORDS]
        self.words = [tuple(dict.fromkeys(f for f in t if f)) for t in toks]  # the ways to spell each word
        self.phrases = tuple(dict.fromkeys(" ".join(t[i] for t in toks) for i in range(3))) if toks else ()

    def match_words(self, vocab: dict[str, int]) -> list[dict[str, tuple[int, int]]]:
        """For each query word: the words of the vocabulary it matches, with (kind, distance), kind 0 the
        same word, 1 its start, 2 inside a longer word, 3 within a typo or two."""
        out = []
        for variants in self.words:
            found: dict[str, tuple[int, int]] = {}

            def put(w, how):
                if how < found.get(w, (9, 9)):
                    found[w] = how

            for v in variants:
                n = len(v)
                if n < 4:  # short words: only the word itself or words starting with it
                    for w in vocab:
                        if w.startswith(v):
                            put(w, (0 if w == v else 1, 0))
                    continue
                k = 1 if n <= 7 else 2
                vm, head, reach = char_mask(v), frozenset(v[:k + 1]), 2 * k + 1
                for w, wm in vocab.items():
                    if v in w:
                        put(w, (0 if w == v else 1 if w.startswith(v) else 2, 0))
                    # cheap tests first: within k edits, one of the first k+1 letters of v is among the
                    # first 2k+1 of w, and at most k of v's letters are missing from w
                    elif len(w) >= n - k and not head.isdisjoint(w[:reach]) and bin(vm & ~wm).count("1") <= k:
                        d = fuzzy_prefix(v, w, k)
                        if d is not None:
                            put(w, (3, d))
            out.append(found)
        return out

    def score(self, e: Entry, found: list[dict], sets: list[frozenset]) -> int | None:
        hows = []
        for f, s in zip(found, sets):
            hit = e.words & s
            if not hit:
                return None
            hows.append(min(f[w] for w in hit))
        exact = start = False
        for t in e.phrases:
            t = " " + t + " "
            for p in self.phrases:
                if " " + p in t:
                    start = True
                    if " " + p + " " in t:
                        exact = True
        if exact:
            s = 100  # the whole query as it stands, word for word
        elif start:
            s = 90  # the whole query, the last word only begun
        elif all(h[0] == 0 for h in hows):
            s = 80
        elif all(h[0] <= 1 for h in hows):
            s = 70
        else:
            s = max(20, 50 - 3 * sum(h[0] == 2 for h in hows) - 5 * sum(h[1] for h in hows))
        return s + (TITLE_BONUS if e.kind == "title" else 0)

    def snippet(self, e: Entry, sets: list[frozenset]) -> str:
        """About SNIPPET characters of the text around the first word that matched, … where cut."""
        text = e.text
        if len(text) <= SNIPPET:
            return text
        pos = 0
        for m in WORD_RE.finditer(text):
            if any(f in s for f in forms(m.group()) if f for s in sets):
                pos = m.start()
                break
        start = max(0, pos - SNIPPET // 3)
        end = min(len(text), start + SNIPPET)
        start = max(0, end - SNIPPET)
        if start > 0:  # do not cut words in half
            sp = text.find(" ", start, pos)
            if sp != -1:
                start = sp + 1
        if end < len(text):
            sp = text.rfind(" ", pos, end)
            if sp > pos:
                end = sp
        return ("…" if start > 0 else "") + text[start:end] + ("…" if end < len(text) else "")


class Book:
    """What the store hands over per notebook: slug, title, modified and the indexed pages in order."""
    __slots__ = ("slug", "title", "modified", "title_index", "pages")

    def __init__(self, slug: str, title: str, modified: str, title_index: Indexed, pages: list[tuple[int, str, Indexed]]):
        self.slug, self.title, self.modified, self.title_index, self.pages = slug, title, modified, title_index, pages


def merged_vocab(books: list[Book], cache: dict | None = None) -> dict[str, int]:
    """All words of all pages. Kept in cache while the pages' Indexed objects stay the same (the store
    makes new ones only for changed page files), so typing a query does not merge them again each time."""
    key = tuple(ix for b in books for ix in [b.title_index] + [p[2] for p in b.pages])
    if cache is not None and key in cache:
        return cache[key]
    vocab: dict[str, int] = {}
    for ix in key:
        vocab.update(ix.vocab)
    if cache is not None:
        if len(cache) >= 4:
            cache.clear()
        cache[key] = vocab
    return vocab


def run(q: str, books: list[Book], limit: int = 200, cache: dict | None = None) -> list[dict]:
    """Hits sorted by score, then by notebook (most recently changed first), then by page order."""
    query = Query(q)
    if not query.words:
        return []
    found = query.match_words(merged_vocab(books, cache))
    sets = [frozenset(f) for f in found]
    if not all(sets):
        return []
    rarest = min(sets, key=len)
    books = sorted(books, key=lambda b: b.slug)
    books.sort(key=lambda b: str(b.modified or ""), reverse=True)
    hits = []
    for rank, b in enumerate(books):
        for page_ix, pid, ix in [(None, None, b.title_index)] + b.pages:
            if any(s.isdisjoint(ix.words) for s in sets):
                continue
            for n, e in enumerate(ix.entries):
                if e.words.isdisjoint(rarest):
                    continue
                s = query.score(e, found, sets)
                if s is not None:
                    hits.append((-s, rank, -1 if page_ix is None else page_ix, n, b, page_ix, pid, e))
    best = heapq.nsmallest(limit, hits, key=lambda h: h[:4])
    return [{"slug": b.slug, "notebook": b.title, "page": page_ix, "pageId": pid, "kind": e.kind,
             "text": query.snippet(e, sets), "bb": e.bb, "score": -neg}
            for neg, _, _, _, b, page_ix, pid, e in best]
