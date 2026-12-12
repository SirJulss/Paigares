"""Compile the exported .tex to PDF with whatever TeX is installed: latexmk, pdflatex or tectonic.
With the pixel font (MinecrafTeX) it needs LuaLaTeX."""
from __future__ import annotations

import shutil
import subprocess
import tempfile
from pathlib import Path


def engines() -> dict:
    return {name: shutil.which(name) for name in ("latexmk", "pdflatex", "lualatex", "tectonic")}


def engine_name(lua: bool = False) -> str | None:
    e = engines()
    if lua:
        return "lualatex" if e["lualatex"] else None
    for name in ("latexmk", "pdflatex", "tectonic"):
        if e[name] and (name != "latexmk" or e["pdflatex"]):
            return name
    return None


PIXEL_FILES = Path(__file__).resolve().parent.parent / "static" / "vendor" / "minecraftex"


def compile_pdf(tex_path: Path, lua: bool = False, timeout: float = 240) -> dict:
    """Build in a scratch folder (no aux files next to the notes), copy the PDF back on success."""
    name = engine_name(lua)
    if not name:
        return {"ok": False, "log": "Kein LaTeX gefunden. Installiere TeX Live (siehe README) oder tectonic."}
    with tempfile.TemporaryDirectory(prefix="kladde-") as tmp:
        src = Path(tmp) / "doc.tex"
        shutil.copy2(tex_path, src)
        if lua:  # MinecrafTeX: its package and fonts go next to the document (fontpath=./)
            for extra in list(PIXEL_FILES.glob("*.sty")) + list(PIXEL_FILES.glob("*.ttf")):
                shutil.copy2(extra, tmp)
        base = ["-interaction=nonstopmode", "-halt-on-error", "-no-shell-escape"]
        cmd = {
            "latexmk": ["latexmk", "-pdf", "-quiet", *[f"-pdflatex=pdflatex {' '.join(base)} %O %S"], "doc.tex"],
            "pdflatex": ["pdflatex", *base, "doc.tex"],
            "lualatex": ["lualatex", *base, "doc.tex"],
            "tectonic": ["tectonic", "--keep-logs", "doc.tex"],
        }[name]
        try:
            r = subprocess.run(cmd, cwd=tmp, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)
            out = (r.stdout + r.stderr).decode("utf-8", "replace")
            ok = r.returncode == 0 and (Path(tmp) / "doc.pdf").is_file()
        except subprocess.TimeoutExpired:
            return {"ok": False, "engine": name, "log": f"{name} hat nach {timeout:.0f} s abgebrochen."}
        log_file = Path(tmp) / "doc.log"
        log = log_file.read_text("utf-8", "replace") if log_file.is_file() else out
        if not ok:
            return {"ok": False, "engine": name, "log": error_excerpt(log)}
        pdf = tex_path.with_suffix(".pdf")
        shutil.copy2(Path(tmp) / "doc.pdf", pdf)
        return {"ok": True, "engine": name, "pdf": str(pdf)}


def error_excerpt(log: str, lines: int = 14) -> str:
    """The first LaTeX error and the lines after it, or the end of the log."""
    ls = log.splitlines()
    for i, ln in enumerate(ls):
        if ln.startswith("!"):
            return "\n".join(ls[i:i + lines])
    return "\n".join(ls[-lines:])
