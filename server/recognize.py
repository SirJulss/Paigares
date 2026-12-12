"""Reading one piece of handwriting: a line of notes, a table cell or a label in a drawing.

The text model reads every piece. When its reading is nothing but a formula, the math model reads
the same strokes again (drawn tighter, as it was trained) and its reading is used: it was right more
often on formulas (Mathboard's evaluation, docs/BOARD_BACKENDS.md there).
"""
from __future__ import annotations

import base64
import re
import hashlib
import threading
import time
from collections import OrderedDict

from .cleanup import clean_latex, clean_reading, math_only, tidy_spacing
from .models import Model, ModelError

# The rules sit in the system message, before the image: llama-server keeps that prefix cached, so
# only the image and the one-line task are processed for each piece.
SYSTEM = r"""You transcribe handwritten lecture notes of a computer science student from images.
You copy exactly what is written; you never solve, complete, correct or translate anything.{lang}
Rules:
- Output only the transcription, on one line. No code fences, no quotes, no comments.
- Words stay plain text.
- Put every mathematical expression, formula, variable, set or symbol into $...$ as LaTeX, for example $q_0 \in Q$, $\frac{{a}}{{b}}$, $x \leq y$.
- If the whole image is a formula, output only $...$ with the formula.
- Copy spelling, capital letters and punctuation exactly as written. Numbers stay as written.
- If nothing readable is written (a doodle or a shape), output exactly: NONE"""
# per notebook language; other languages get no hint
LANG = {
    "de": " The notes are mostly German: keep ä, ö, ü and ß.",
    "en": " The notes are mostly English.",
}
TASK = {
    "line": "Transcribe this handwritten line.",
    "cell": "This is one cell of a handwritten table. Transcribe it. A number or a word is plain text; "
            "a single variable letter is math, like $x$.",
    "label": "This is a short label next to a drawing: a state name, an edge label or an axis name. "
             "Transcribe it. State names and single letters are math, like $q_0$ or $a$.",
    "code": "This is one handwritten line of program code or pseudocode. Transcribe it exactly as plain text, "
            "keeping every symbol, bracket, operator and the indentation. Here: no LaTeX and no $ signs.",
}
# Uni-MuMER's training prompt, verbatim (phxember/Uni-MuMER-Data); the image comes first, no system message.
UNIMUMER_PROMPT = (
    "I have an image of a handwritten mathematical expression. "
    "Please write out the expression of the formula in the image using LaTeX format."
)
KINDS = ("line", "cell", "label", "code")
MAX_PNG = 6 << 20


def system_for(lang: str) -> str:
    return SYSTEM.format(lang=LANG.get(lang, ""))


def png_b64(data_url: str | None) -> str | None:
    """A data:image/png;base64 URL (or bare base64) -> checked base64, or None."""
    if not data_url:
        return None
    b64 = data_url.split(",", 1)[1] if data_url.startswith("data:") else data_url
    raw = base64.b64decode(b64, validate=False)
    if len(raw) > MAX_PNG or not raw.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("not a PNG, or too large")
    return base64.b64encode(raw).decode()


def _loose(m: str) -> str:
    m = re.sub(r"\s+", "", m)
    m = re.sub(r"[\^_]\{(\w)\}", r"_\1", m)
    return re.sub(r"[\^_](\w)", r"_\1", m)


class Recognizer:
    def __init__(self, text: Model, math: Model | None, cache_size: int = 2000):
        self.text, self.math = text, math
        self.cache: OrderedDict[str, dict] = OrderedDict()
        self.cache_size = cache_size
        self.lock = threading.Lock()
        # one model computes at a time: on a laptop both share the same cores, and two at once take
        # far longer than one after the other
        self.run = threading.Lock()

    def read(self, kind: str, text_png: str, math_png: str | None = None, lang: str = "en", fresh: bool = False,
             mode: str = "auto") -> dict:
        """lang: the notebook's language ("de", "en"), a hint for the text model. fresh: skip the cache.
        mode: auto (route), text (text model only) or math (math model only: the user says it is a formula)."""
        if mode not in ("auto", "text", "math"):
            raise ValueError(f"unknown mode: {mode}")
        if kind not in KINDS:
            raise ValueError(f"unknown kind: {kind}")
        text_b64, math_b64 = png_b64(text_png), png_b64(math_png)
        if not text_b64:
            raise ValueError("image missing")
        key = hashlib.sha256(f"{kind}|{lang}|{mode}|{text_b64}|{math_b64 or ''}".encode()).hexdigest()
        with self.lock:
            if key in self.cache and not fresh:
                self.cache.move_to_end(key)
                return {**self.cache[key], "cached": True}
        t0 = time.time()
        if mode == "math" and self.math is not None and math_b64:
            with self.run:
                mraw, mt = self.math.chat(math_b64, UNIMUMER_PROMPT, max_tokens=256)
            m = clean_latex(tidy_spacing(mraw))
            out = {"latex": f"${m}$" if m else "", "model": "math", "raw": {"math": mraw}, "timings": {"math": mt},
                   "ms": round((time.time() - t0) * 1000)}
            return self._keep(key, out)
        with self.run:
            raw, timing = self.text.chat(text_b64, TASK[kind], system=system_for(lang), max_tokens=320 if kind == "code" else 256)
        reading = clean_reading(raw, kind)
        out = {"latex": reading, "model": "text", "raw": {"text": raw}, "timings": {"text": timing}}
        formula = math_only(reading) if kind != "code" and mode == "auto" else None
        if formula is not None and math_b64 and self.math is not None and self.math.state in ("ready", "starting"):
            try:
                with self.run:
                    mraw, mt = self.math.chat(math_b64, UNIMUMER_PROMPT, max_tokens=256)
                m = clean_latex(tidy_spacing(mraw))
                out["raw"]["math"] = mraw
                out["timings"]["math"] = mt
                # the same up to spacing and ^ vs _ on a digit (q_1 / q^{1}): the text model's reading
                # is the usual one; anything else: the math model knows formulas better
                if m and _loose(m) != _loose(formula):
                    out["latex"], out["model"] = f"${m}$", "math"
            except ModelError as e:  # the text model's reading stands
                out["math_error"] = str(e)
        out["ms"] = round((time.time() - t0) * 1000)
        return self._keep(key, out)

    def _keep(self, key: str, out: dict) -> dict:
        with self.lock:
            self.cache[key] = out
            while len(self.cache) > self.cache_size:
                self.cache.popitem(last=False)
        return out
