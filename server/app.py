"""The local web server: the pen UI, the notebook API and recognition. Only reachable from this computer."""
from __future__ import annotations

import hashlib
import json
import mimetypes
import os
import re
import subprocess
import sys
import tempfile
import threading
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit

from . import export
from .models import ModelError
from .recognize import Recognizer
from .store import Conflict, Store

STATIC = Path(__file__).resolve().parent.parent / "static"
MAX_JSON = 16 << 20  # recognition images, LaTeX
MAX_NOTEBOOK = 128 << 20  # a whole notebook in one body: old clients saving, imports
MAX_PDF = 300 << 20  # imported PDFs, the handwriting export
CHUNK = 1 << 20
DRAIN = 1 << 20  # an unread body up to this size is read and dropped before an error, larger ones close the connection
mimetypes.add_type("text/javascript", ".js")
mimetypes.add_type("text/javascript", ".mjs")
mimetypes.add_type("font/woff2", ".woff2")


def pixel_files(tex: str) -> list[Path]:
    if "{minecraftex}" not in tex:
        return []
    return sorted(export.PIXEL_FILES.glob("*.sty")) + sorted(export.PIXEL_FILES.glob("*.ttf"))


class HttpError(Exception):
    def __init__(self, code: int, msg: str):
        super().__init__(msg)
        self.code = code


class App:
    def __init__(self, store: Store, recognizer: Recognizer, models: dict, version: str = ""):
        self.store, self.recognizer, self.models, self.version = store, recognizer, models, version

    def status(self) -> dict:
        return {
            "version": self.version,
            "models": {role: m.status() for role, m in self.models.items() if m is not None},
            "latex": export.engine_name(), "lualatex": bool(export.engines()["lualatex"]),
            "data": str(self.store.root),
        }


def make_handler(app: App):
    routes: list[tuple[str, re.Pattern, str]] = []

    def route(method: str, pattern: str):
        def deco(fn):
            routes.append((method, re.compile("^" + pattern + "$"), fn.__name__))
            return fn
        return deco

    class Handler(BaseHTTPRequestHandler):
        server_version = "Kladde"
        protocol_version = "HTTP/1.1"

        def log_message(self, fmt, *args):  # quiet: only errors go to the console
            pass

        # ---------------------------------------------------------- plumbing
        def _host_ok(self) -> bool:
            """Refuse requests for other host names (DNS rebinding) and writes from other web pages."""
            host = (self.headers.get("Host") or "").rsplit(":", 1)[0]
            if host not in ("127.0.0.1", "localhost", "[::1]"):
                return False
            if self.command not in ("GET", "HEAD"):
                origin = self.headers.get("Origin")
                if origin and urlsplit(origin).hostname not in ("127.0.0.1", "localhost", "::1"):
                    return False
            return True

        def _head(self, code: int, ctype: str, length: int, extra: dict | None = None, cache: str = "no-store"):
            self._drop_body()
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(length))
            self.send_header("Cache-Control", cache)
            self.send_header("X-Content-Type-Options", "nosniff")
            for k, v in (extra or {}).items():
                self.send_header(k, v)
            self.end_headers()

        def _send(self, code: int, body: bytes, ctype: str, extra: dict | None = None):
            self._head(code, ctype, len(body), extra)
            if self.command != "HEAD":
                self.wfile.write(body)

        def _json(self, code: int, obj):
            self._send(code, json.dumps(obj, ensure_ascii=False).encode(), "application/json; charset=utf-8")

        def _send_file(self, f: Path, ctype: str, extra: dict | None = None, cache: str = "no-store", ranges: bool = False):
            """Streams the file from disk; with ranges, a single "Range: bytes=a-b" gets 206 and just that part."""
            try:
                fh = open(f, "rb")
            except FileNotFoundError:
                raise HttpError(404, "nicht gefunden")
            with fh:
                size = os.fstat(fh.fileno()).st_size
                start, end, code = 0, size - 1, 200
                extra = dict(extra or {})
                if ranges:
                    extra["Accept-Ranges"] = "bytes"
                    m = re.fullmatch(r"bytes=(\d*)-(\d*)", (self.headers.get("Range") or "").strip())
                    if m and (m[1] or m[2]) and not (m[1] and m[2] and int(m[2]) < int(m[1])):  # else: no valid range, all of it
                        if not m[1]:  # the last n bytes
                            start = max(0, size - int(m[2]))
                        else:
                            start = int(m[1])
                            end = min(size - 1, int(m[2])) if m[2] else size - 1
                        if start >= size or (not m[1] and int(m[2]) == 0):
                            return self._send(416, b"", ctype, {"Content-Range": f"bytes */{size}"})
                        code = 206
                        extra["Content-Range"] = f"bytes {start}-{end}/{size}"
                self._head(code, ctype, end - start + 1, extra, cache)
                if self.command == "HEAD":
                    return
                fh.seek(start)
                left = end - start + 1
                while left > 0:
                    chunk = fh.read(min(CHUNK, left))
                    if not chunk:
                        break
                    self.wfile.write(chunk)
                    left -= len(chunk)

        def _drop_body(self):
            """Before answering without having read the request body: a small one is read and dropped so the
            connection stays usable, after a large one the connection is closed."""
            if self._left <= 0:
                return
            if self._left <= DRAIN:
                try:
                    self.rfile.read(self._left)
                except OSError:
                    self.close_connection = True
            else:
                self.close_connection = True
            self._left = 0

        def _body(self, limit: int = MAX_JSON) -> dict:
            if self._left > limit:
                raise HttpError(413, "zu groß")
            if not (self.headers.get("Content-Type") or "").startswith("application/json"):
                raise HttpError(415, "JSON erwartet")
            raw = self.rfile.read(self._left) if self._left else b""
            self._left = 0
            try:
                body = json.loads(raw or b"{}")
            except ValueError as e:
                raise HttpError(400, f"kein gültiges JSON: {e}")
            if not isinstance(body, dict):
                raise HttpError(400, "JSON-Objekt erwartet")
            return body

        def _pdf_body(self, folder: Path) -> tuple[Path, str]:
            """A raw PDF request body, read in pieces into a temporary file in folder (so it can be renamed
            into place) while hashing it. -> (temporary file, sha256 hex)"""
            if (self.headers.get("Content-Type") or "").split(";")[0].strip().lower() != "application/pdf":
                raise HttpError(415, "PDF erwartet (Content-Type: application/pdf)")
            if self.headers.get("Content-Length") is None:
                raise HttpError(411, "Content-Length fehlt")
            if self._left > MAX_PDF:
                raise HttpError(413, "PDF zu groß (höchstens 300 MB)")
            if self._left < 5:
                raise HttpError(400, "keine PDF-Datei")
            folder.mkdir(parents=True, exist_ok=True)
            fd, tmp = tempfile.mkstemp(dir=folder, prefix=".upload-", suffix=".tmp")
            digest = hashlib.sha256()
            try:
                with os.fdopen(fd, "wb") as f:
                    first = True
                    while self._left > 0:
                        chunk = self.rfile.read(min(CHUNK, self._left))
                        if not chunk:
                            self._left, self.close_connection = 0, True
                            raise HttpError(400, "Upload abgebrochen")
                        self._left -= len(chunk)
                        if first and not chunk.startswith(b"%PDF-"):
                            raise HttpError(400, "keine PDF-Datei")
                        first = False
                        digest.update(chunk)
                        f.write(chunk)
                    f.flush()
                    os.fsync(f.fileno())
            except BaseException:
                Path(tmp).unlink(missing_ok=True)
                raise
            return Path(tmp), digest.hexdigest()

        def _dispatch(self):
            try:
                self._left = max(0, int(self.headers.get("Content-Length") or 0))
            except ValueError:
                self._left, self.close_connection = 0, True
            path = unquote(urlsplit(self.path).path)
            try:
                if not self._host_ok():
                    raise HttpError(403, "nur lokal")
                for method, rx, name in routes:
                    m = rx.match(path)
                    if m and method == self.command.replace("HEAD", "GET"):
                        return getattr(self, name)(*m.groups())
                if self.command in ("GET", "HEAD"):
                    return self.static(path)
                raise HttpError(404, "unbekannt")
            except HttpError as e:
                self._json(e.code, {"error": str(e)})
            except KeyError:
                self._json(404, {"error": "nicht gefunden"})
            except Conflict as e:
                self._json(409, {"error": "Das Notizbuch wurde in einem anderen Fenster geändert.", "rev": e.args[0]})
            except ModelError as e:
                self._json(503, {"error": str(e)})
            except ValueError as e:
                self._json(400, {"error": str(e)})
            except (BrokenPipeError, ConnectionResetError):
                pass
            except Exception as e:  # noqa: BLE001
                traceback.print_exc()
                self._json(500, {"error": f"{type(e).__name__}: {e}"})

        do_GET = do_HEAD = do_POST = do_PUT = do_DELETE = _dispatch

        # ---------------------------------------------------------- static files
        def static(self, path: str):
            rel = "index.html" if path in ("/", "") else path.lstrip("/")
            f = (STATIC / rel).resolve()
            if STATIC.resolve() not in f.parents or not f.is_file():
                raise HttpError(404, "nicht gefunden")
            ctype = mimetypes.guess_type(f.name)[0] or "application/octet-stream"
            if ctype.startswith("text/") or ctype.endswith("javascript"):
                ctype += "; charset=utf-8"
            self._send(200, f.read_bytes(), ctype)

        # ---------------------------------------------------------- API
        @route("GET", r"/api/status")
        def api_status(self):
            self._json(200, app.status())

        @route("GET", r"/api/notebooks")
        def api_list(self):
            self._json(200, {"notebooks": app.store.list()})

        @route("POST", r"/api/notebooks")
        def api_create(self):
            b = self._body(MAX_NOTEBOOK)
            self._json(201, app.store.create(str(b.get("title") or "Notizen"), b.get("notebook")))

        @route("GET", r"/api/notebooks/([a-z0-9-]+)")
        def api_get(self, slug):
            self._json(200, app.store.get(slug))

        @route("PUT", r"/api/notebooks/([a-z0-9-]+)")
        def api_put(self, slug):
            """{rev, meta, order, pages: {id: page, only the changed ones}, tex?}; the old form
            {rev, notebook: {..., pages: [...]}, tex?} still works and writes every page."""
            b = self._body(MAX_NOTEBOOK)
            if isinstance(b.get("notebook"), dict):
                rev = app.store.put(slug, b["notebook"], b.get("rev"))
            elif any(b.get(k) is not None for k in ("meta", "order", "pages")):
                rev = app.store.save(slug, b.get("rev"), b.get("meta"), b.get("order"), b.get("pages"))
            else:
                raise HttpError(400, "notebook fehlt")
            if isinstance(b.get("tex"), str):
                app.store.put_tex(slug, b["tex"], pixel_files(b["tex"]))
            self._json(200, {"rev": rev})

        @route("DELETE", r"/api/notebooks/([a-z0-9-]+)")
        def api_delete(self, slug):
            app.store.trash(slug)
            self._json(200, {"ok": True})

        @route("POST", r"/api/notebooks/([a-z0-9-]+)/pdf")
        def api_pdf(self, slug):
            b = self._body()
            if isinstance(b.get("tex"), str):
                tex = app.store.put_tex(slug, b["tex"], pixel_files(b["tex"]))
            else:
                tex = app.store.dir(slug) / f"{slug}.tex"
                if not tex.is_file():
                    raise HttpError(404, "noch kein .tex exportiert")
            r = export.compile_pdf(tex, lua="{minecraftex}" in tex.read_text("utf-8"))
            r.pop("pdf", None)
            self._json(200 if r["ok"] else 422, r)

        @route("GET", r"/api/notebooks/([a-z0-9-]+)/(pdf|tex)")
        def api_file(self, slug, ext):
            f = app.store.dir(slug) / f"{slug}.{ext}"
            if not f.is_file():
                raise HttpError(404, "noch nicht erzeugt")
            ctype = "application/pdf" if ext == "pdf" else "text/x-tex; charset=utf-8"
            self._send(200, f.read_bytes(), ctype, {"Content-Disposition": f'inline; filename="{slug}.{ext}"'})

        @route("POST", r"/api/notebooks/([a-z0-9-]+)/files")
        def api_file_add(self, slug):
            """An imported PDF as the raw body; stored under the start of its SHA-256."""
            tmp, digest = self._pdf_body(app.store.folder(slug) / "files")
            name, size, new = app.store.add_file(slug, tmp, digest)
            self._json(201 if new else 200, {"name": name, "size": size})

        @route("GET", r"/api/notebooks/([a-z0-9-]+)/files/([^/]*)")
        def api_file_get(self, slug, name):
            self._send_file(app.store.file(slug, name), "application/pdf",
                            cache="private, max-age=31536000, immutable", ranges=True)

        @route("POST", r"/api/notebooks/([a-z0-9-]+)/export")
        def api_export_put(self, slug):
            """The handwriting PDF the client rendered, as the raw body: <slug>/<slug>-handschrift.pdf."""
            tmp, _ = self._pdf_body(app.store.folder(slug))
            self._json(200, {"path": str(app.store.put_export(slug, tmp).absolute())})

        @route("GET", r"/api/notebooks/([a-z0-9-]+)/export")
        def api_export_get(self, slug):
            f = app.store.export_path(slug)
            if not f.is_file():
                raise HttpError(404, "noch nicht exportiert")
            self._send_file(f, "application/pdf", {"Content-Disposition": f'attachment; filename="{slug}-handschrift.pdf"'})

        @route("GET", r"/api/search")
        def api_search(self):
            """?q=words[&slug=notebook] -> {hits: [{slug, notebook, page, pageId, kind, text, bb, score}]}"""
            qs = parse_qs(urlsplit(self.path).query)
            q = (qs.get("q") or [""])[0][:500]
            slug = (qs.get("slug") or [""])[0] or None
            self._json(200, {"hits": app.store.search(q, slug)})

        @route("POST", r"/api/notebooks/([a-z0-9-]+)/open")
        def api_open(self, slug):
            d = app.store.dir(slug)
            opener = "xdg-open" if sys.platform.startswith("linux") else "open"
            subprocess.Popen([opener, str(d)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            self._json(200, {"ok": True, "path": str(d)})

        @route("POST", r"/api/recognize")
        def api_recognize(self):
            b = self._body()
            r = app.recognizer.read(str(b.get("kind") or "line"), b.get("text"), b.get("math"), str(b.get("lang") or "de"),
                                     bool(b.get("fresh")), str(b.get("mode") or "auto"))
            self._json(200, r)

    return Handler


class Server(ThreadingHTTPServer):
    daemon_threads = True

    def handle_error(self, request, client_address):
        if not isinstance(sys.exc_info()[1], (BrokenPipeError, ConnectionResetError, TimeoutError)):
            super().handle_error(request, client_address)


def serve(app: App, port: int) -> ThreadingHTTPServer:
    httpd = Server(("127.0.0.1", port), make_handler(app))
    httpd.daemon_threads = True
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    return httpd
