"""Notebooks on disk, one folder each, so the files are easy to find and to back up:

    ~/Kladde/<slug>/notebook.json           title, settings, nextId, the page order and rev; written last
                                            on every save, it is the point where a save counts
    ~/Kladde/<slug>/pages/<pageId>.json     one page each, exactly as the client sent it
    ~/Kladde/<slug>/pages/.deleted/         pages taken out of the notebook, kept for recovery
    ~/Kladde/<slug>/files/<sha256:20>.pdf   imported PDFs, named by their content
    ~/Kladde/<slug>/<slug>.tex, <slug>.pdf  the LaTeX export and its PDF
    ~/Kladde/<slug>/<slug>-handwriting.pdf  the pages as written, rendered by the client
    ~/Kladde/<slug>/notebook.json.bak       a notebook from before one file per page, as it was

A save rewrites only the pages that changed, so a thick notebook saves as fast as a thin one.

Kladde started out in German. Folders and files from then get their English names when Kladde starts:
pages/.geloescht becomes pages/.deleted (also on every save), the trash ~/Kladde/.papierkorb becomes
~/Kladde/.trash, and <slug>-handschrift.pdf becomes <slug>-handwriting.pdf when it is next asked for."""
from __future__ import annotations

import json
import os
import re
import shutil
import sys
import tempfile
import threading
import time
import unicodedata
from pathlib import Path

from . import search

SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")
PAGE_ID_RE = re.compile(r"[A-Za-z0-9_-]{1,64}")  # always fullmatch: $ would let a trailing newline through
PAGE_FILE_RE = re.compile(r"([A-Za-z0-9_-]{1,64})\.json")
FILE_RE = re.compile(r"[0-9a-f]{20}\.pdf")
DELETED = ".deleted"  # in pages/: removed pages, <id>.json, then <id>.2.json, <id>.3.json, ...
OLD_DELETED = ".geloescht"  # its name in the German version
TRASH, OLD_TRASH = ".trash", ".papierkorb"  # in the data folder: deleted notebooks
EXPORT, OLD_EXPORT = "-handwriting.pdf", "-handschrift.pdf"  # <slug> + this: the handwriting PDF
DELETED_FILE_RE = re.compile(r"([A-Za-z0-9_-]{1,64})(?:\.([0-9]+))?\.json")
SERVER_KEYS = ("pages", "order", "rev", "created", "modified", "slug")  # the client cannot set these in meta
UMLAUT = str.maketrans({"ä": "ae", "ö": "oe", "ü": "ue", "ß": "ss", "Ä": "ae", "Ö": "oe", "Ü": "ue"})


class Conflict(Exception):
    pass


def slugify(title: str) -> str:
    s = unicodedata.normalize("NFKD", title.translate(UMLAUT)).encode("ascii", "ignore").decode().lower()
    s = re.sub(r"[^a-z0-9]+", "-", s).strip("-")[:48]
    return s or "notes"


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


def dumps(obj) -> bytes:
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode()


def now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%S%z")


def split_pages(pages: list, strict: bool) -> tuple[list[str], dict[str, dict]]:
    """A list of page objects (the old single-file form) as page order and pages by id. strict: refuse
    pages without a usable id; otherwise (old files, imports) such pages get a new one."""
    taken = {p["id"] for p in pages if isinstance(p, dict) and isinstance(p.get("id"), str)}
    order, out = [], {}
    for i, p in enumerate(pages):
        if not isinstance(p, dict):
            if strict:
                raise ValueError(f"page {i + 1} is not an object")
            continue
        pid = p.get("id")
        if not (isinstance(pid, str) and PAGE_ID_RE.fullmatch(pid)) or pid in out:
            if strict:
                raise ValueError(f"invalid or duplicate page id: {pid!r}")
            n = i + 1
            while f"p{n}" in taken:
                n += 1
            pid = f"p{n}"
            taken.add(pid)
            p = {**p, "id": pid}
        order.append(pid)
        out[pid] = p
    return order, out


def page_order(meta: dict) -> list[str]:
    order = meta.get("order")
    return [p for p in order if isinstance(p, str) and PAGE_ID_RE.fullmatch(p)] if isinstance(order, list) else []


class Store:
    def __init__(self, root: Path):
        self.root = root
        self.root.mkdir(parents=True, exist_ok=True)
        self.lock = threading.Lock()  # one writer at a time; readers of a whole notebook too
        self._search_lock = threading.Lock()
        self._meta_cache: dict[str, tuple] = {}  # slug -> (file key, (title, modified, order, title index))
        self._page_cache: dict[tuple[str, str], tuple] = {}  # (slug, page id) -> (file key, search.Indexed)
        self._vocab_cache: dict = {}  # see search.merged_vocab
        for d in self.root.iterdir():
            if SLUG_RE.match(d.name) and (d / "pages" / OLD_DELETED).is_dir():
                self._move_old_deleted(d / "pages")
        self._move_old_trash()

    def dir(self, slug: str) -> Path:
        if not SLUG_RE.match(slug):
            raise KeyError(slug)
        return self.root / slug

    def folder(self, slug: str) -> Path:
        """The folder of a notebook that exists."""
        d = self.dir(slug)
        if not (d / "notebook.json").is_file():
            raise KeyError(slug)
        return d

    # ------------------------------------------------------------------ notebooks
    def list(self) -> list[dict]:
        """Only notebook.json is read: the page count is the length of the page order."""
        out = []
        for d in self.root.iterdir():
            f = d / "notebook.json"
            if not (d.is_dir() and SLUG_RE.match(d.name) and f.is_file()):
                continue
            try:
                nb = json.loads(f.read_text("utf-8"))
            except (OSError, ValueError):
                continue
            if not isinstance(nb, dict):
                continue
            pages = nb.get("order") if isinstance(nb.get("order"), list) else nb.get("pages")  # not converted yet
            settings = nb.get("settings") if isinstance(nb.get("settings"), dict) else {}
            out.append({"slug": d.name, "title": nb.get("title") or d.name, "modified": nb.get("modified", ""),
                        "pages": len(pages) if isinstance(pages, list) else 0,
                        "hasPdf": (d / f"{d.name}.pdf").is_file(), "color": settings.get("color")})
        return sorted(out, key=lambda n: n["modified"], reverse=True)

    def create(self, title: str, notebook: dict | None = None) -> dict:
        meta = {
            "version": 1, "title": title.strip() or "Notes", "created": now(), "modified": now(), "rev": 1,
            "settings": {"tableStyle": "booktabs", "pixel": False},  # no lang: the client fills it in
        }
        pages: list = []
        if isinstance(notebook, dict):
            meta.update({k: v for k, v in notebook.items() if k not in SERVER_KEYS})
            meta["title"] = title.strip() or notebook.get("title") or "Notes"
            if isinstance(notebook.get("pages"), list):
                pages = notebook["pages"]
        order, by_id = split_pages(pages, strict=False)
        if not order:
            order, by_id = ["p1"], {"p1": {"id": "p1", "title": "", "strokes": [], "results": {}, "overrides": {}, "unitTypes": []}}
        with self.lock:
            base = slugify(title)
            slug, i = base, 2
            while (self.root / slug).exists():
                slug, i = f"{base}-{i}", i + 1
            d = self.root / slug
            for pid in order:
                write_atomic(d / "pages" / f"{pid}.json", dumps(by_id[pid]))
            meta["order"] = order
            write_atomic(d / "notebook.json", dumps(meta))
        return self._assemble(slug, meta, [by_id[pid] for pid in order])

    def get(self, slug: str) -> dict:
        """The whole notebook in one piece, pages in order, as the client knows it."""
        with self.lock:
            meta = self._read_meta(slug)
            d = self.dir(slug)
            pages = [p for p in (self._read_page(d, pid) for pid in page_order(meta)) if p is not None]
        return self._assemble(slug, meta, pages)

    def put(self, slug: str, nb: dict, rev: int | None) -> int:
        """Save the old way: the whole notebook with all its pages."""
        if not isinstance(nb.get("pages"), list):
            raise ValueError("pages missing")
        order, pages = split_pages(nb["pages"], strict=True)
        return self.save(slug, rev, {k: v for k, v in nb.items() if k != "pages"}, order, pages)

    def save(self, slug: str, rev: int | None, meta: dict | None = None, order: list | None = None,
             pages: dict | None = None) -> int:
        """Save title, settings and page order (meta, order; None keeps them as they are) and the pages
        that changed. rev must be the revision the client loaded, so two windows cannot overwrite each
        other. Pages written first, notebook.json last; pages no longer in the order go to
        pages/.deleted. Nothing is written if anything is wrong."""
        pages = {} if pages is None else pages
        if not isinstance(pages, dict):
            raise ValueError("pages must be an object {id: page}")
        if meta is not None and not isinstance(meta, dict):
            raise ValueError("meta must be an object")
        if order is not None:
            if not isinstance(order, list) or not all(isinstance(p, str) and PAGE_ID_RE.fullmatch(p) for p in order):
                raise ValueError("order must be a list of valid page ids")
            if len(set(order)) != len(order):
                raise ValueError("order lists a page twice")
        for pid, page in pages.items():
            if not PAGE_ID_RE.fullmatch(pid):
                raise ValueError(f"invalid page id: {pid!r}")
            if not isinstance(page, dict):
                raise ValueError(f"page {pid} is not an object")
            if page.get("id", pid) != pid:
                raise ValueError(f"page {pid} has the id {page.get('id')!r}")
        with self.lock:
            cur = self._read_meta(slug)
            if rev is not None and rev != cur.get("rev"):
                raise Conflict(cur.get("rev"))
            d = self.dir(slug)
            pdir = d / "pages"
            order = page_order(cur) if order is None else order
            listed = set(order)
            stray = [pid for pid in pages if pid not in listed]
            if stray:
                raise ValueError(f"pages not in order: {', '.join(stray)}")
            missing = [pid for pid in order if pid not in pages and not (pdir / f"{pid}.json").is_file()]
            if missing:
                raise ValueError(f"pages missing: {', '.join(missing)}")
            for pid, page in pages.items():
                self._write_page(pdir / f"{pid}.json", dumps(page))
            new = {k: v for k, v in (cur if meta is None else meta).items() if k not in SERVER_KEYS}
            new.update(order=list(order), created=cur.get("created") or now(), modified=now(),
                       rev=(cur.get("rev") if isinstance(cur.get("rev"), int) else 0) + 1)
            write_atomic(d / "notebook.json", dumps(new))
            self._retire(pdir, listed)
            return new["rev"]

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
        """Deleting moves the folder to ~/Kladde/.trash, so nothing is lost by a wrong click."""
        d = self.dir(slug)
        if not d.is_dir():
            raise KeyError(slug)
        bin_ = self.root / TRASH
        bin_.mkdir(exist_ok=True)
        with self.lock:
            shutil.move(str(d), str(bin_ / f"{slug}-{time.strftime('%Y%m%d-%H%M%S')}"))

    # ------------------------------------------------------------------ PDFs
    def add_file(self, slug: str, tmp: Path, digest: str) -> tuple[str, int, bool]:
        """An imported PDF, already received into tmp (in the notebook's files/ folder): kept under the
        start of its SHA-256, so the same file twice is stored once. -> (name, size, new)"""
        name = digest[:20] + ".pdf"
        target = self.folder(slug) / "files" / name
        if target.is_file():
            tmp.unlink(missing_ok=True)
            return name, target.stat().st_size, False
        os.replace(tmp, target)
        return name, target.stat().st_size, True

    def file(self, slug: str, name: str) -> Path:
        if not FILE_RE.fullmatch(name):
            raise KeyError(name)
        f = self.dir(slug) / "files" / name
        if not f.is_file():
            raise KeyError(name)
        return f

    def export_path(self, slug: str) -> Path:
        """<slug>-handwriting.pdf; one exported by the German version (-handschrift.pdf) is renamed first."""
        d = self.dir(slug)
        new, old = d / f"{slug}{EXPORT}", d / f"{slug}{OLD_EXPORT}"
        if not new.exists() and old.is_file() and not old.is_symlink():
            try:
                os.rename(old, new)
            except OSError:
                return old
        return new

    def put_export(self, slug: str, tmp: Path) -> Path:
        """The handwriting PDF the client rendered, received into tmp next to it; replaces the last one."""
        p = self.dir(slug) / f"{slug}{EXPORT}"
        os.replace(tmp, p)
        (p.parent / f"{slug}{OLD_EXPORT}").unlink(missing_ok=True)
        return p

    # ------------------------------------------------------------------ search
    def search(self, q: str, slug: str | None = None, limit: int = 200) -> list[dict]:
        """Hits in titles, handwriting and PDF text; see search.py. Page files are parsed again only when
        they changed (same inode, mtime and size: the cached index entries are used)."""
        if slug is not None:
            self.folder(slug)
            slugs = [slug]
        else:
            slugs = [d.name for d in self.root.iterdir() if SLUG_RE.match(d.name) and (d / "notebook.json").is_file()]
        books, seen = [], set()
        with self._search_lock:
            for s in slugs:
                try:
                    books.append(self._search_book(s, seen))
                except (OSError, ValueError, KeyError):
                    continue
            for k in [k for k in self._page_cache if (slug is None or k[0] == slug) and k not in seen]:
                del self._page_cache[k]
            if slug is None:
                for s in set(self._meta_cache) - set(slugs):
                    del self._meta_cache[s]
            return search.run(q, books, limit, self._vocab_cache)

    def _search_book(self, slug: str, seen: set) -> search.Book:
        d = self.root / slug
        f = d / "notebook.json"
        with open(f, "rb") as fh:
            key, hit = _key(fh), self._meta_cache.get(slug)
            meta = None if hit and hit[0] == key else json.loads(fh.read())
        if meta is not None:
            if not isinstance(meta, dict):
                raise ValueError(slug)
            if isinstance(meta.get("pages"), list):  # still one file: convert it first
                with self.lock:
                    meta = self._read_meta(slug)
                key = _key(f)
            title = str(meta.get("title") or slug)
            # the same title keeps the same index object, so search.merged_vocab's cache stays valid
            title_index = hit[1][3] if hit and hit[1][0] == title else search.index_title(meta.get("title"))
            hit = (key, (title, str(meta.get("modified") or ""), page_order(meta), title_index))
            self._meta_cache[slug] = hit
        title, modified, order, title_index = hit[1]
        pages = []
        for i, pid in enumerate(order):
            try:
                with open(d / "pages" / f"{pid}.json", "rb") as fh:
                    key = _key(fh)
                    got = self._page_cache.get((slug, pid))
                    if not got or got[0] != key:
                        got = (key, search.index_page(json.loads(fh.read())))
                        self._page_cache[(slug, pid)] = got
            except (OSError, ValueError):
                continue
            seen.add((slug, pid))
            pages.append((i, pid, got[1]))
        return search.Book(slug, title, modified, title_index, pages)

    # ------------------------------------------------------------------ inside
    def _read_meta(self, slug: str) -> dict:
        """notebook.json; one still in the old single-file form (all pages inside) is converted first:
        pages into pages/, the old file kept as notebook.json.bak. Call with the lock held."""
        d = self.dir(slug)
        f = d / "notebook.json"
        if not f.is_file():
            raise KeyError(slug)
        nb = json.loads(f.read_text("utf-8"))
        if not isinstance(nb, dict):
            raise ValueError(f"{f} is not a notebook")
        if isinstance(nb.get("pages"), list):
            order, pages = split_pages(nb["pages"], strict=False)
            for pid in order:
                write_atomic(d / "pages" / f"{pid}.json", dumps(pages[pid]))
            shutil.copy2(f, d / "notebook.json.bak")
            nb = {k: v for k, v in nb.items() if k not in ("pages", "order")}
            nb["order"] = order
            write_atomic(f, dumps(nb))
        return nb

    @staticmethod
    def _read_page(d: Path, pid: str) -> dict | None:
        f = d / "pages" / f"{pid}.json"
        try:
            page = json.loads(f.read_text("utf-8"))
        except (OSError, ValueError) as e:
            print(f"Kladde: cannot read page {f}, left out: {e}", file=sys.stderr)
            return None
        if not isinstance(page, dict):
            return None
        page["id"] = pid
        return page

    @staticmethod
    def _write_page(f: Path, data: bytes) -> None:
        """Atomically, and not at all if the file already holds exactly this."""
        try:
            if f.stat().st_size == len(data) and f.read_bytes() == data:
                return
        except FileNotFoundError:
            pass
        write_atomic(f, data)

    @staticmethod
    def _retire(pdir: Path, keep: set) -> None:
        """Page files not in the order go to pages/.deleted; an older copy there is never overwritten."""
        if not pdir.is_dir():
            return
        Store._move_old_deleted(pdir)
        gone = pdir / DELETED
        for entry in os.scandir(pdir):
            m = PAGE_FILE_RE.fullmatch(entry.name)
            if not m or m.group(1) in keep or not entry.is_file(follow_symlinks=False):
                continue
            gone.mkdir(exist_ok=True)
            os.replace(entry.path, _free_name(gone, m.group(1)))

    def _move_old_trash(self) -> None:
        """~/Kladde/.papierkorb (the German version's trash) becomes ~/Kladde/.trash: renamed if there is no
        .trash yet, else its notebooks are moved over; a name taken in .trash stays where it was."""
        old, new = self.root / OLD_TRASH, self.root / TRASH
        if old.is_symlink() or not old.is_dir():
            return
        try:
            if not new.exists():
                os.rename(old, new)
                return
            for entry in os.scandir(old):
                if not (new / entry.name).exists():
                    os.rename(entry.path, new / entry.name)
            old.rmdir()
        except OSError as e:
            print(f"Kladde: could not move {old} to {new}: {e}", file=sys.stderr)

    @staticmethod
    def _move_old_deleted(pdir: Path) -> None:
        """pages/.geloescht (the German version's name) becomes pages/.deleted: renamed if there is no
        .deleted yet, else its pages are moved over one by one under the next free number, oldest first,
        so nothing is overwritten. If that fails, what is left stays in the old folder."""
        old, new = pdir / OLD_DELETED, pdir / DELETED
        if old.is_symlink() or not old.is_dir():
            return
        try:
            if not new.exists():
                os.rename(old, new)
                return
            found = []
            for entry in os.scandir(old):
                m = DELETED_FILE_RE.fullmatch(entry.name)
                if m and entry.is_file(follow_symlinks=False):
                    found.append((m.group(1), int(m.group(2) or 1), entry.path))
            for pid, _, path in sorted(found):
                os.replace(path, _free_name(new, pid))
        except OSError as e:
            print(f"Kladde: could not move {old} to {new}: {e}", file=sys.stderr)
            return
        try:
            old.rmdir()
        except OSError:
            pass  # something else is in it: leave it

    @staticmethod
    def _assemble(slug: str, meta: dict, pages: list[dict]) -> dict:
        return {"slug": slug, **{k: v for k, v in meta.items() if k not in ("order", "pages", "slug")}, "pages": pages}


def _free_name(folder: Path, pid: str) -> Path:
    """Where a removed page goes in pages/.deleted: <id>.json, or <id>.2.json, <id>.3.json, ... if taken."""
    target, n = folder / f"{pid}.json", 2
    while target.exists():
        target, n = folder / f"{pid}.{n}.json", n + 1
    return target


def _key(f) -> tuple[int, int, int]:
    """What tells a file version apart: inode (files are replaced, never rewritten), mtime and size."""
    st = os.fstat(f.fileno()) if hasattr(f, "fileno") else os.stat(f)
    return st.st_ino, st.st_mtime_ns, st.st_size
