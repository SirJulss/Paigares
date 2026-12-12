"""The local web server: the pen UI, the notebook API and recognition. Only reachable from this computer."""
from __future__ import annotations

import json
import mimetypes
import re
import subprocess
import sys
import threading
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

from . import export
from .models import ModelError
from .recognize import Recognizer
from .store import Conflict, Store

STATIC = Path(__file__).resolve().parent.parent / "static"
MAX_BODY = 64 << 20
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

        def _send(self, code: int, body: bytes, ctype: str, extra: dict | None = None):
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            for k, v in (extra or {}).items():
                self.send_header(k, v)
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(body)

        def _json(self, code: int, obj):
            self._send(code, json.dumps(obj, ensure_ascii=False).encode(), "application/json; charset=utf-8")

        def _body(self) -> dict:
            n = int(self.headers.get("Content-Length") or 0)
            if n > MAX_BODY:
                raise HttpError(413, "zu groß")
            if not (self.headers.get("Content-Type") or "").startswith("application/json"):
                raise HttpError(415, "JSON erwartet")
            try:
                return json.loads(self.rfile.read(n) or b"{}")
            except ValueError as e:
                raise HttpError(400, f"kein gültiges JSON: {e}")

        def _dispatch(self):
            if not self._host_ok():
                return self._json(403, {"error": "nur lokal"})
            path = unquote(urlsplit(self.path).path)
            try:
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
            b = self._body()
            self._json(201, app.store.create(str(b.get("title") or "Notizen"), b.get("notebook")))

        @route("GET", r"/api/notebooks/([a-z0-9-]+)")
        def api_get(self, slug):
            self._json(200, app.store.get(slug))

        @route("PUT", r"/api/notebooks/([a-z0-9-]+)")
        def api_put(self, slug):
            b = self._body()
            if not isinstance(b.get("notebook"), dict):
                raise HttpError(400, "notebook fehlt")
            rev = app.store.put(slug, b["notebook"], b.get("rev"))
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
