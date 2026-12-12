"""Turn what a model wrote into clean LaTeX.

clean_latex, tidy_spacing and their helpers are from Mathboard by mrcal17
(github.com/mrcal17/mathboard, MIT licence, see THIRD_PARTY_NOTICES.md), lightly trimmed.
The functions below them handle Kladde's text lines: words with $...$ math in between.
"""
from __future__ import annotations

import re

# ------------------------------------------------------------------ from Mathboard (MIT)
MATRIX_RE = re.compile(r"(\\begin\{([pbvBV]?matrix)\})(.*?)(\\end\{\2\})", re.S)
CELL_FIX = {"(": "1", ")": "1", "|": "1", r"\bigcirc": "0", r"\circ": "0", "o": "0", "O": "0"}
EMPTY_MATRIX_RE = re.compile(r"\\begin\{([pbvBV]?matrix)\}[\s&\\]*\\end\{\1\}")
LONE_CELL_RE = re.compile(r"\\begin\{matrix\}(.*)\\end\{matrix\}", re.S)
TEXT_DASH_RE = re.compile(r"\\(?:text|mathrm)\{\s*(?:-{1,3}|\u2013|\u2014)\s*\}")
TEXT_NONE_RE = re.compile(r"\\(?:text|mathrm|textbf|texttt)\{\s*NONE\s*\.?\s*\}", re.I)
FILLER_RE = re.compile(r"\\(?:[,;:! ]|quad|qquad|displaystyle|textstyle|text|mathrm|boxed)(?![A-Za-z])|[{}\s~&]")
SHORT_MATRIX_RE = re.compile(r"(?<![A-Za-z{])\\?([pbvBV]?matrix)\s*\{")
NEST_RE = re.compile(r"\\begin\{[^}]*\}|\\end\{[^}]*\}|\\[{}&=\\]|[{}]|\n|&|=")


def _expand_short_matrices(t: str) -> str:
    out, i = [], 0
    for m in SHORT_MATRIX_RE.finditer(t):
        if m.start() < i:
            continue
        depth, j = 1, m.end()
        while j < len(t) and depth:
            if t[j] == "\\":
                j += 2
                continue
            depth += {"{": 1, "}": -1}.get(t[j], 0)
            j += 1
        if depth:
            break
        env = m.group(1)
        out += [t[i:m.start()], rf"\begin{{{env}}} {t[m.end():j - 1].strip()} \end{{{env}}}"]
        i = j
    return "".join(out) + t[i:]


def _fix_matrix_cells(m: re.Match) -> str:
    rows = []
    for row in m.group(3).split("\\\\"):
        cells = [c.replace(c.strip(), CELL_FIX[c.strip()]) if c.strip() in CELL_FIX else c for c in row.split("&")]
        rows.append("&".join(cells))
    return m.group(1) + "\\\\".join(rows) + m.group(4)


def _top_level(t: str, char: str) -> list[int]:
    """Positions of `char` (a newline, & or =) outside braces and environments."""
    depth, out = 0, []
    for m in NEST_RE.finditer(t):
        s = m.group()
        if s == "{" or s.startswith("\\begin"):
            depth += 1
        elif s == "}" or s.startswith("\\end"):
            depth -= 1
        elif s == char and depth <= 0:
            out.append(m.start())
    return out


def _stack_lines(t: str) -> str:
    """Raw newlines between written lines: stack them (aligned at = when every line has one)."""
    cuts = _top_level(t, "\n")
    if not cuts:
        return t
    lines = [t[a + 1:b] for a, b in zip([-1] + cuts, cuts + [len(t)])]
    lines = [re.sub(r"\\\\\s*$", "", ln.strip()).strip() for ln in lines]
    lines = [ln for ln in lines if ln]
    if len(lines) < 2:
        return " ".join(lines)
    eqs = [_top_level(ln, "=") for ln in lines]
    if any(_top_level(ln, "&") for ln in lines):
        return r"\begin{aligned} " + r" \\ ".join(lines) + r" \end{aligned}"
    if all(eqs):
        rows = [f"{ln[:e[0]].rstrip()} &{ln[e[0]:]}" for ln, e in zip(lines, eqs)]
        return r"\begin{aligned} " + r" \\ ".join(rows) + r" \end{aligned}"
    return r"\begin{gathered} " + r" \\ ".join(lines) + r" \end{gathered}"


def clean_latex(text: str) -> str:
    """Strip the wrappers models like to add; return '' for 'nothing to transcribe'."""
    t = re.sub(r"<think>.*?</think>", "", text, flags=re.S).strip()
    t = re.sub(r"^```[A-Za-z]*\s*", "", t)
    t = re.sub(r"\s*```$", "", t).strip()
    t = re.sub(r"^(latex|LaTeX)\s*:\s*", "", t)
    for a, b in (("$$", "$$"), ("\\[", "\\]"), ("\\(", "\\)"), ("$", "$")):
        inner = t[len(a):-len(b)]
        if t.startswith(a) and t.endswith(b) and inner.strip() and a not in inner and b not in inner:
            t = inner.strip()
            break
    m = re.fullmatch(r"\\begin\{(equation\*?|displaymath|math)\}(.*)\\end\{\1\}", t, flags=re.S)
    if m:
        t = m.group(2).strip()
    if t.strip(" .").upper() == "NONE" or TEXT_NONE_RE.fullmatch(t.strip()):
        return ""
    t = re.sub(r"\\(begin|end)\s+\{", r"\\\1{", t)
    t = MATRIX_RE.sub(_fix_matrix_cells, _expand_short_matrices(t))
    if EMPTY_MATRIX_RE.search(t) or any(not FILLER_RE.sub("", c.group(3).replace("\\\\", "")) for c in MATRIX_RE.finditer(t)):
        return ""
    m = LONE_CELL_RE.fullmatch(t.strip())
    if m and "\\end{matrix}" not in m.group(1) and not _top_level(m.group(1), "&") and not _top_level(m.group(1), "\\\\"):
        t = m.group(1).strip()
    t = TEXT_DASH_RE.sub("-", _stack_lines(t))
    return t if FILLER_RE.sub("", t.replace("\\\\", "")) else ""


def tidy_spacing(text: str) -> str:
    """Uni-MuMER writes CROHME-style spaced tokens (x ^ { 2 }); make them read like hand-typed LaTeX."""
    out = []
    for tok in re.findall(r"\\[A-Za-z]+|\\.|\s+|.", text.strip(), flags=re.S):
        if tok.isspace():
            continue
        if out and re.fullmatch(r"\\[A-Za-z]+", out[-1]) and tok[0].isalpha():
            out.append(" ")
        if tok in ("&", "\\\\"):
            tok = f" {tok} "
        out.append(tok)
    return re.sub(r" {2,}", " ", "".join(out)).strip()


# ------------------------------------------------------------------ Kladde: text with $math$
def segments(t: str) -> list[tuple[bool, str]]:
    """Split at $...$ (\\( \\), \\[ \\] and $$ $$ count too) into (is_math, text); \\$ stays text."""
    t = re.sub(r"\\\((.*?)\\\)", lambda m: f"${m.group(1)}$", t, flags=re.S)
    t = re.sub(r"\\\[(.*?)\\\]", lambda m: f"${m.group(1)}$", t, flags=re.S)
    t = re.sub(r"\$\$(.*?)\$\$", lambda m: f"${m.group(1)}$", t, flags=re.S)
    out, buf, math, i = [], "", False, 0
    while i < len(t):
        c = t[i]
        if c == "\\" and i + 1 < len(t):
            buf += t[i:i + 2]
            i += 2
            continue
        if c == "$":
            if buf:
                out.append((math, buf))
            buf, math = "", not math
        else:
            buf += c
        i += 1
    if buf:
        out.append((math, buf))
    return out


def math_only(t: str) -> str | None:
    """The formula when a reading is nothing but one $...$ (trailing punctuation allowed), else None."""
    segs = segments(re.sub(r"[.,;]\s*$", "", t.strip()))
    if len(segs) == 1 and segs[0][0] and segs[0][1].strip():
        return segs[0][1].strip()
    return None


LATEX_HINT = re.compile(r"\\[A-Za-z]+|[\^_]\{|[\^_][A-Za-z0-9]")
# what a model may put before its reading, in English or (for German notes) in German
PREAMBLE = re.compile(r"^(?:transcription|transkription|output|text|answer|antwort|latex)\s*:\s*", re.I)
REPEAT = re.compile(r"(.{3,40}?)\1{4,}$", re.S)


OPERATOR = re.compile(r"[=<>+\-*/|≤≥≠→⇒∈]+|\\[A-Za-z]+")


def _dollar_bare_math(t: str) -> str:
    """LaTeX written without $ signs: put $ around the words that are math, and the operators between them."""
    toks = t.split(" ")
    is_m = [bool(LATEX_HINT.search(w)) for w in toks]
    for i, w in enumerate(toks):  # an operator between two math words joins them
        if not is_m[i] and OPERATOR.fullmatch(w) and 0 < i < len(toks) - 1 and is_m[i - 1] and (is_m[i + 1] or LATEX_HINT.search(toks[i + 1]) or len(toks[i + 1]) <= 3):
            is_m[i] = is_m[i + 1] = True
    out, run = [], []
    for w, m in zip(toks + [""], is_m + [False]):
        if m:
            run.append(w)
            continue
        if run:
            out.append("$" + " ".join(run) + "$")
            run = []
        if w:
            out.append(w)
    return " ".join(out)


def clean_reading(raw: str, kind: str = "line") -> str:
    """A text-model reading of one line, cell or label -> one line of text with $math$, or ''."""
    t = re.sub(r"<think>.*?</think>", "", raw or "", flags=re.S).strip()
    t = re.sub(r"^```[A-Za-z]*\s*", "", t)
    t = re.sub(r"\s*```$", "", t).strip()
    t = PREAMBLE.sub("", t)
    m = REPEAT.search(t)  # a model stuck in a loop: keep one copy
    if m:
        t = t[:m.start()] + m.group(1)
    if kind == "code":
        return "" if t.strip().upper() == "NONE" else t.rstrip()
    if len(t) >= 2 and t[0] == t[-1] and t[0] in "\"'`" and t[0] not in t[1:-1]:
        t = t[1:-1].strip()
    t = " ".join(t.split())
    if t.strip(" .").upper() == "NONE" or TEXT_NONE_RE.fullmatch(t):
        return ""
    if "$" not in t and "\\(" not in t and "\\[" not in t and LATEX_HINT.search(t):
        t = _dollar_bare_math(t)
    segs = segments(t)
    out = []
    for is_math, s in segs:
        if is_math:
            c = clean_latex(s)
            if c:
                out.append(f"${c}$")
        else:
            out.append(s)
    t = re.sub(r"\s{2,}", " ", "".join(out)).strip()
    f = math_only(t)
    if f is not None and re.fullmatch(r"-?\d+(?:[.,]\d+)?", f):  # $12$ is just 12
        t = f
    return t
