"""Notebooks on disk: ~/Kladde/<name>/notebook.json with the strokes and readings, plus the .tex and
.pdf exported next to it, so the files are easy to find and to back up."""
from __future__ import annotations

import json
import os
import re
import shutil
import tempfile
import threading
import time
import unicodedata
from pathlib import Path

SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")
UMLAUT = str.maketrans({"ä": "ae", "ö": "oe", "ü": "ue", "ß": "ss", "Ä": "ae", "Ö": "oe", "Ü": "ue"})


class Conflict(Exception):
    pass


def slugify(title: str) -> str:
    s = unicodedata.normalize("NFKD", title.translate(UMLAUT)).encode("ascii", "ignore").decode().lower()
    s = re.sub(r"[^a-z0-9]+", "-", s).strip("-")[:48]
    return s or "notizen"


def write_atomic(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=path.parent, prefix="." + path.name, suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, path)
    except BaseException:
        Path(tmp).unlink(missing_ok=True)
        raise


def now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%S%z")


class Store:
    def __init__(self, root: Path):
        self.root = root
        self.root.mkdir(parents=True, exist_ok=True)
        self.lock = threading.Lock()

    def dir(self, slug: str) -> Path:
        if not SLUG_RE.match(slug):
            raise KeyError(slug)
        return self.root / slug

    def list(self) -> list[dict]:
        out = []
        for d in self.root.iterdir():
            f = d / "notebook.json"
            if not (d.is_dir() and SLUG_RE.match(d.name) and f.is_file()):
                continue
            try:
                nb = json.loads(f.read_text("utf-8"))
            except (OSError, ValueError):
                continue
            out.append({"slug": d.name, "title": nb.get("title") or d.name, "modified": nb.get("modified", ""),
                        "pages": len(nb.get("pages", [])), "hasPdf": (d / f"{d.name}.pdf").is_file()})
        return sorted(out, key=lambda n: n["modified"], reverse=True)

    def create(self, title: str, notebook: dict | None = None) -> dict:
        with self.lock:
            base = slugify(title)
            slug, i = base, 2
            while (self.root / slug).exists():
                slug, i = f"{base}-{i}", i + 1
            nb = {
                "version": 1, "title": title.strip() or "Notizen", "created": now(), "modified": now(), "rev": 1,
                "settings": {"lang": "de", "tableStyle": "booktabs", "pixel": False},
                "pages": [{"id": "p1", "title": "", "strokes": [], "results": {}, "overrides": {}, "unitTypes": []}],
            }
            if notebook:
                nb.update({k: v for k, v in notebook.items() if k not in ("created", "rev")})
                nb["title"] = title.strip() or nb.get("title") or "Notizen"
            write_atomic(self.root / slug / "notebook.json", json.dumps(nb, ensure_ascii=False).encode())
            return {"slug": slug, **nb}

    def get(self, slug: str) -> dict:
        f = self.dir(slug) / "notebook.json"
        if not f.is_file():
            raise KeyError(slug)
        return {"slug": slug, **json.loads(f.read_text("utf-8"))}

    def put(self, slug: str, nb: dict, rev: int | None) -> int:
        """Save; rev must be the revision the client loaded, so two windows cannot overwrite each other."""
        with self.lock:
            cur = self.get(slug)
            if rev is not None and rev != cur.get("rev"):
                raise Conflict(cur.get("rev"))
            nb = {k: v for k, v in nb.items() if k != "slug"}
            nb["created"] = cur.get("created", now())
            nb["modified"] = now()
            nb["rev"] = (cur.get("rev") or 0) + 1
            d = self.dir(slug)
            f = d / "notebook.json"
            if f.is_file():  # one step back, in case something goes wrong
                shutil.copy2(f, d / "notebook.json.bak")
            write_atomic(f, json.dumps(nb, ensure_ascii=False, separators=(",", ":")).encode())
            return nb["rev"]

    def put_tex(self, slug: str, tex: str, extra_files: list[Path] | None = None) -> Path:
        """The exported .tex; extra_files (MinecrafTeX's package and fonts) go next to it once, so the
        folder compiles on its own."""
        d = self.dir(slug)
        p = d / f"{slug}.tex"
        write_atomic(p, tex.encode("utf-8"))
        for f in extra_files or []:
            if not (d / f.name).is_file():
                shutil.copy2(f, d / f.name)
        return p

    def trash(self, slug: str) -> None:
        """Deleting moves the folder to ~/Kladde/.papierkorb, nothing is lost by a wrong click."""
        d = self.dir(slug)
        if not d.is_dir():
            raise KeyError(slug)
        bin_ = self.root / ".papierkorb"
        bin_.mkdir(exist_ok=True)
        shutil.move(str(d), str(bin_ / f"{slug}-{time.strftime('%Y%m%d-%H%M%S')}"))
