"""Server tests with a stand-in for llama-server, so they run without the models.

    python3 -m unittest discover -s tests -p 'test_*.py'
"""
import base64
import hashlib
import http.client
import io
import json
import os
import shutil
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

import kladde  # noqa: E402
from server import export  # noqa: E402
from server.app import App, serve  # noqa: E402
from server.cleanup import clean_reading, math_only, segments  # noqa: E402
from server.models import Model  # noqa: E402
from server.recognize import Recognizer  # noqa: E402
from server.search import forms, fuzzy_prefix  # noqa: E402
from server.store import Store, slugify  # noqa: E402

PDF = b"%PDF-1.4\n" + bytes(range(256)) * 40 + b"\n%%EOF\n"


def tiny_png() -> str:
    from zlib import compress, crc32
    import struct
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", crc32(t + d) & 0xFFFFFFFF)
    raw = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 0, 0, 0, 0)) + chunk(b"IDAT", compress(b"\x00\xff")) + chunk(b"IEND", b"")
    return "data:image/png;base64," + base64.b64encode(raw).decode()


class FakeLlama:
    """Answers like llama-server: /health, /v1/models and chat completions with a scripted reply."""
    def __init__(self, model_name, replies):
        self.calls = []
        outer = self

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def _j(self, obj):
                b = json.dumps(obj).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(b)))
                self.end_headers()
                self.wfile.write(b)

            def do_GET(self):
                if self.path == "/health":
                    return self._j({"status": "ok"})
                return self._j({"data": [{"id": model_name}]})

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                outer.calls.append(body)
                task = body["messages"][-1]["content"][1]["text"]
                reply = next((r for k, r in replies.items() if k in task), "NONE")
                self._j({"choices": [{"message": {"content": reply}}], "timings": {"prompt_n": 10, "predicted_n": 5, "prompt_ms": 1, "predicted_ms": 1}})

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.port = self.httpd.server_address[1]
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()


class CleanupTest(unittest.TestCase):
    def test_readings(self):
        self.assertEqual(clean_reading("```\nStart state $q_0 \\in Q$\n```"), "Start state $q_0 \\in Q$")
        self.assertEqual(clean_reading("NONE"), "")
        self.assertEqual(clean_reading("\\frac{a}{b}"), "$\\frac{a}{b}$")
        self.assertEqual(clean_reading("We have \\delta(q,a) = p for all"), "We have $\\delta(q,a) = p$ for all")
        self.assertEqual(clean_reading("$0$"), "0")
        self.assertEqual(clean_reading("Transcription: \"Hello\""), "Hello")
        self.assertEqual(clean_reading("Transkription: Hallo"), "Hallo", "the German preamble too")
        self.assertEqual(clean_reading("for (int i = 0; i < n; i++) {", "code"), "for (int i = 0; i < n; i++) {")
        self.assertEqual(math_only("$x^2$."), "x^2")
        self.assertIsNone(math_only("a $x$"))
        self.assertEqual(segments("a \\$ b"), [(False, "a \\$ b")])
        self.assertEqual(slugify("Theoretische Informatik: Übung 3"), "theoretische-informatik-uebung-3")


class SearchUnitTest(unittest.TestCase):
    def test_forms(self):
        self.assertEqual(forms("Übergänge"), ("übergänge", "ubergange", "uebergaenge"))
        self.assertEqual(forms("Straße")[0], "strasse")
        self.assertEqual(forms("ÜBUNG"), ("übung", "ubung", "uebung"), "decomposed umlaut, upper case")

    def test_fuzzy_prefix(self):
        self.assertEqual(fuzzy_prefix("atomaten", "automaten", 2), 1)
        self.assertEqual(fuzzy_prefix("atonaten", "automaten", 2), 2)
        self.assertEqual(fuzzy_prefix("autoamt", "automat", 1), 1, "a swap of neighbours is one edit")
        self.assertEqual(fuzzy_prefix("atomat", "automatentheorie", 1), 1, "a typo at the start of a longer word")
        self.assertIsNone(fuzzy_prefix("atonat", "automat", 1))
        self.assertIsNone(fuzzy_prefix("abcd", "xyzw", 1))


class ServerTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp(prefix="kladde-test-"))
        cls.text = FakeLlama("Qwen3VL-2B-Instruct-Q8_0.gguf", {
            "cell": "$\\alpha$", "label": "$q_1$", "code": "```\nx = 1\n```", "line": "$x ^ 2$",
        })
        cls.math = FakeLlama("Uni-MuMER-Qwen3-VL-2B.Q8_0.gguf", {"formula": "q ^ { 1 }"})
        mk = lambda role, fake, name: Model(role, cls.tmp / name, cls.tmp / "p", fake.port, None, cls.tmp / f"{role}.log")
        cls.models = {"text": mk("text", cls.text, "Qwen3VL-2B-Instruct-Q8_0.gguf"), "math": mk("math", cls.math, "Uni-MuMER-Qwen3-VL-2B.Q8_0.gguf")}
        for m in cls.models.values():
            m.model_path.write_bytes(b"x")
            (cls.tmp / "p").write_bytes(b"x")
            m.start()
            assert m.wait_ready(10), m.status()
        cls.store = Store(cls.tmp / "Kladde")
        cls.httpd = serve(App(cls.store, Recognizer(cls.models["text"], cls.models["math"]), cls.models, "test"), 0)
        cls.base = f"http://127.0.0.1:{cls.httpd.server_address[1]}"

    @classmethod
    def tearDownClass(cls):
        cls.httpd.shutdown()
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def req(self, method, path, body=None, headers=None):
        data = json.dumps(body).encode() if body is not None else None
        h = {"Content-Type": "application/json", **(headers or {})}
        r = urllib.request.Request(self.base + path, data, h, method=method)
        try:
            with urllib.request.urlopen(r, timeout=30) as resp:
                raw = resp.read()
                return resp.status, (json.loads(raw) if resp.headers.get_content_type() == "application/json" else raw)
        except urllib.error.HTTPError as e:
            return e.code, json.loads(e.read() or b"{}")

    def raw(self, method, path, data=None, headers=None):
        r = urllib.request.Request(self.base + path, data, headers or {}, method=method)
        try:
            with urllib.request.urlopen(r, timeout=30) as resp:
                return resp.status, resp.headers, resp.read()
        except urllib.error.HTTPError as e:
            return e.code, e.headers, e.read()

    def make(self, title, pages, **meta):
        """A notebook with these pages, saved the new way."""
        _, nb = self.req("POST", "/api/notebooks", {"title": title})
        body = {"rev": nb["rev"], "meta": {"title": nb["title"], "settings": nb["settings"], "nextId": 1, **meta},
                "order": [p["id"] for p in pages], "pages": {p["id"]: p for p in pages}}
        code, r = self.req("PUT", f"/api/notebooks/{nb['slug']}", body)
        self.assertEqual(code, 200, r)
        return nb["slug"], r["rev"]

    def snapshot(self, slug):
        d = self.store.root / slug
        return {str(f.relative_to(d)): (f.read_bytes(), f.stat().st_mtime_ns) for f in sorted(d.rglob("*")) if f.is_file()}

    def search(self, q, slug=None):
        qs = urllib.parse.urlencode({"q": q, **({"slug": slug} if slug else {})})
        code, r = self.req("GET", f"/api/search?{qs}")
        self.assertEqual(code, 200, r)
        return r["hits"]

    # ---------------------------------------------------------------- storage, one file per page
    def test_migration_of_single_file_notebook(self):
        d = self.store.root / "old-notebook"
        d.mkdir()
        old = {"version": 1, "title": "Old notebook", "created": "2025-01-01T10:00:00+0100", "modified": "2025-01-02T10:00:00+0100",
               "rev": 7, "nextId": 5, "settings": {"lang": "de", "color": "#c33"}, "extra": {"keep": True},
               "pages": [{"id": "p1", "title": "One", "strokes": [{"id": 1}]}, {"title": "no id", "strokes": []},
                         {"id": "p1", "title": "twice", "strokes": []}]}
        raw = json.dumps(old).encode()
        (d / "notebook.json").write_bytes(raw)
        lst = {n["slug"]: n for n in self.req("GET", "/api/notebooks")[1]["notebooks"]}
        self.assertEqual((lst["old-notebook"]["pages"], lst["old-notebook"]["color"]), (3, "#c33"), "listed before conversion")
        code, nb = self.req("GET", "/api/notebooks/old-notebook")
        self.assertEqual(code, 200, nb)
        self.assertEqual([p["title"] for p in nb["pages"]], ["One", "no id", "twice"])
        ids = [p["id"] for p in nb["pages"]]
        self.assertEqual(ids[0], "p1")
        self.assertEqual(len(set(ids)), 3, "pages without or with a taken id get a new one")
        self.assertEqual((nb["slug"], nb["title"], nb["rev"], nb["nextId"], nb["extra"]), ("old-notebook", "Old notebook", 7, 5, {"keep": True}))
        self.assertNotIn("order", nb)
        self.assertEqual((d / "notebook.json.bak").read_bytes(), raw, "the old file is kept")
        meta = json.loads((d / "notebook.json").read_text())
        self.assertNotIn("pages", meta)
        self.assertEqual(meta["order"], ids)
        for p in nb["pages"]:
            self.assertEqual(json.loads((d / "pages" / f"{p['id']}.json").read_text()), p)
        code, again = self.req("GET", "/api/notebooks/old-notebook")
        self.assertEqual(again, nb, "converted once, same notebook after")
        code, r = self.req("PUT", "/api/notebooks/old-notebook", {"rev": 7, "meta": {"title": "Old notebook"}, "order": ids})
        self.assertEqual((code, r["rev"]), (200, 8))
        self.assertEqual((d / "notebook.json.bak").read_bytes(), raw, "a save does not replace the old file")

    def test_put_writes_only_the_pages_sent(self):
        pages = [{"id": f"p{i}", "title": f"Page {i}", "strokes": [{"id": i, "pts": [[i, i, 0.5]]}]} for i in (1, 2, 3)]
        slug, rev = self.make("Only changed pages", pages)
        d = self.store.root / slug
        old = 1_600_000_000_000_000_000
        for i in (1, 2, 3):
            os.utime(d / "pages" / f"p{i}.json", ns=(old, old))
        before = self.snapshot(slug)
        page2 = {**pages[1], "strokes": [{"id": 9, "pts": [[9, 9, 0.5]]}]}
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {
            "rev": rev, "meta": {"title": "Renamed", "settings": {"color": "#36c"}, "nextId": 10, "pages": "ignored", "own": 1},
            "order": ["p1", "p2", "p3"], "pages": {"p2": page2}, "tex": "\\documentclass{article}"})
        self.assertEqual((code, r["rev"]), (200, rev + 1), r)
        after = self.snapshot(slug)
        for f in ("pages/p1.json", "pages/p3.json"):
            self.assertEqual(after[f], before[f], f"{f} untouched: same bytes, same mtime")
        self.assertNotEqual(after["pages/p2.json"], before["pages/p2.json"])
        self.assertTrue((d / f"{slug}.tex").is_file())
        meta = json.loads((d / "notebook.json").read_text())
        self.assertEqual((meta["title"], meta["own"], meta["order"], meta["rev"]), ("Renamed", 1, ["p1", "p2", "p3"], rev + 1))
        self.assertNotIn("pages", meta)
        code, nb = self.req("GET", f"/api/notebooks/{slug}")
        self.assertEqual(nb["pages"], [pages[0], page2, pages[2]])
        self.assertEqual((nb["title"], nb["nextId"], nb["rev"]), ("Renamed", 10, rev + 1))
        # the same page again, unchanged: not rewritten either
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"rev": rev + 1, "meta": nb, "order": ["p1", "p2", "p3"], "pages": {"p1": pages[0]}})
        self.assertEqual(code, 200, r)
        self.assertEqual(self.snapshot(slug)["pages/p1.json"], before["pages/p1.json"])
        # a conflict: the current rev comes back, nothing is written
        before = self.snapshot(slug)
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"rev": rev, "meta": nb, "order": ["p1"], "pages": {"p1": page2 | {"id": "p1"}}})
        self.assertEqual((code, r["rev"]), (409, rev + 2))
        self.assertEqual(self.snapshot(slug), before)
        lst = {n["slug"]: n for n in self.req("GET", "/api/notebooks")[1]["notebooks"]}
        (d / "pages" / "p3.json").write_text("broken")  # the list does not read pages
        lst2 = {n["slug"]: n for n in self.req("GET", "/api/notebooks")[1]["notebooks"]}
        self.assertEqual((lst[slug]["pages"], lst[slug]["color"], lst[slug]["title"]), (3, "#36c", "Renamed"))
        self.assertEqual(lst2[slug]["pages"], 3)
        self.assertIn("hasPdf", lst[slug])

    def test_removed_pages_are_kept_aside(self):
        pages = [{"id": i, "strokes": []} for i in ("a", "b", "c")]
        slug, rev = self.make("Pages gone", pages)
        d = self.store.root / slug
        self.assertFalse((d / "pages" / "p1.json").exists(), "the first page of a new notebook, not in the order: put aside")
        self.assertTrue((d / "pages" / ".deleted" / "p1.json").is_file())
        b = (d / "pages" / "b.json").read_bytes()
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"rev": rev, "meta": {"title": "x"}, "order": ["a", "c"]})
        self.assertEqual(code, 200, r)
        self.assertEqual((d / "pages" / ".deleted" / "b.json").read_bytes(), b)
        self.assertFalse((d / "pages" / "b.json").exists())
        self.assertEqual([p["id"] for p in self.req("GET", f"/api/notebooks/{slug}")[1]["pages"]], ["a", "c"])
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"rev": r["rev"], "meta": {}, "order": ["b", "a", "c"], "pages": {"b": {"id": "b", "strokes": [1]}}})
        self.assertEqual(code, 200, r)
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"rev": r["rev"], "meta": {}, "order": ["a", "c"]})
        self.assertEqual((d / "pages" / ".deleted" / "b.json").read_bytes(), b, "never overwritten")
        self.assertEqual(json.loads((d / "pages" / ".deleted" / "b.2.json").read_text())["strokes"], [1])

    def test_bad_saves_change_nothing(self):
        slug, rev = self.make("Bad saves", [{"id": "p1", "strokes": []}, {"id": "p2", "strokes": []}])
        before = self.snapshot(slug)
        page = {"strokes": [1]}
        for body in (
            {"order": ["p1", "p2", "../x"], "pages": {"../x": page}},  # bad id
            {"order": ["p1", "p2", "a b"]},
            {"order": ["p1", "p2", "p3\n"], "pages": {"p3\n": page}},
            {"order": ["p1", "p2", "x" * 65], "pages": {"x" * 65: page}},
            {"order": ["p1", "p2", "new"]},  # unknown id: neither on disk nor sent
            {"order": ["p1"], "pages": {"p2": page}},  # a page not in the order
            {"order": ["p1", "p2", "p1"]},  # twice
            {"order": ["p1", "p2"], "pages": {"p2": {"id": "p1"}}},  # wrong id inside
            {"order": ["p1", "p2"], "pages": {"p2": [1]}},
            {"order": "p1"},
            {"order": ["p1", "p2"], "pages": [page]},
            {"notebook": {"title": "old", "pages": [{"id": "p1"}, {"id": "p1"}]}},  # old form, twice
            {"notebook": {"title": "old", "pages": [{"strokes": []}]}},  # old form, no id
            {"notebook": {"title": "old"}},
            {},
        ):
            code, r = self.req("PUT", f"/api/notebooks/{slug}", {"rev": rev, "meta": {"title": "x"}, **body} if body else {"rev": rev})
            self.assertEqual(code, 400, (body, r))
            self.assertEqual(self.snapshot(slug), before, body)
        self.assertEqual(self.req("GET", f"/api/notebooks/{slug}")[1]["rev"], rev)
        self.assertEqual(self.req("PUT", "/api/notebooks/does-not-exist", {"rev": 1, "order": []})[0], 404)

    def test_old_form_put(self):
        _, nb = self.req("POST", "/api/notebooks", {"title": "Old form"})
        slug = nb["slug"]
        nb["pages"].append({"id": "p2", "title": "two", "strokes": [{"id": 3}]})
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"notebook": nb, "rev": nb["rev"]})
        self.assertEqual((code, r["rev"]), (200, 2))
        d = self.store.root / slug
        self.assertEqual(json.loads((d / "pages" / "p2.json").read_text())["title"], "two")
        nb["pages"] = nb["pages"][::-1][:1]
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"notebook": nb, "rev": 2})
        self.assertEqual(code, 200, r)
        got = self.req("GET", f"/api/notebooks/{slug}")[1]
        self.assertEqual([p["id"] for p in got["pages"]], ["p2"])
        self.assertTrue((d / "pages" / ".deleted" / "p1.json").is_file())
        self.assertEqual(json.loads((d / "notebook.json").read_text())["order"], ["p2"])

    def test_create_from_title(self):
        code, nb = self.req("POST", "/api/notebooks", {"title": "Fresh notebook"})
        self.assertEqual(code, 201, nb)
        self.assertEqual(nb["settings"], {"tableStyle": "booktabs", "pixel": False}, "no lang: the client fills it in")
        self.assertNotIn("lang", json.loads((self.store.root / nb["slug"] / "notebook.json").read_text())["settings"])
        code, nb = self.req("POST", "/api/notebooks", {})
        self.assertEqual(code, 201, nb)
        self.assertEqual(nb["title"], "Notes")
        self.assertTrue(nb["slug"].startswith("notes"), nb["slug"])
        self.assertEqual(slugify("数学"), "notes", "a title with nothing to make a folder name of")

    def test_create_with_notebook(self):
        ex = {"title": "Import", "nextId": 3, "settings": {"lang": "en"}, "rev": 99, "order": ["zzz"],
              "pages": [{"id": "x1", "strokes": [{"id": 1}]}, {"strokes": [{"id": 2}]}, "broken", {"id": ["p9"]}]}
        code, nb = self.req("POST", "/api/notebooks", {"title": "Imported", "notebook": ex})
        self.assertEqual(code, 201, nb)
        self.assertEqual((nb["title"], nb["rev"], nb["nextId"], nb["settings"]), ("Imported", 1, 3, {"lang": "en"}))
        ids = [p["id"] for p in nb["pages"]]
        self.assertEqual(ids[0], "x1")
        self.assertEqual(len(set(ids)), 3, "pages without a usable id get one, non-pages are dropped")
        d = self.store.root / nb["slug"]
        meta = json.loads((d / "notebook.json").read_text())
        self.assertEqual(meta["order"], ids)
        self.assertNotIn("pages", meta)
        self.assertEqual(sorted(f.name for f in (d / "pages").glob("*.json")), sorted(f"{i}.json" for i in ids))
        self.assertEqual(self.req("GET", f"/api/notebooks/{nb['slug']}")[1], nb)

    # ---------------------------------------------------------------- imported PDFs
    def test_file_upload_and_download(self):
        slug, _ = self.make("With PDF", [{"id": "p1"}])
        name = hashlib.sha256(PDF).hexdigest()[:20] + ".pdf"
        url = f"/api/notebooks/{slug}/files"
        code, _, body = self.raw("POST", url, PDF, {"Content-Type": "application/pdf"})
        self.assertEqual((code, json.loads(body)), (201, {"name": name, "size": len(PDF)}))
        f = self.store.root / slug / "files" / name
        mtime = f.stat().st_mtime_ns
        code, _, body = self.raw("POST", url, PDF, {"Content-Type": "application/pdf", "Origin": "http://127.0.0.1:8765"})
        self.assertEqual((code, json.loads(body)), (200, {"name": name, "size": len(PDF)}), "the same file again")
        self.assertEqual(f.stat().st_mtime_ns, mtime)
        self.assertEqual(self.raw("POST", url, PDF, {"Content-Type": "text/plain"})[0], 415)
        self.assertEqual(self.raw("POST", url, b"GIF89a" + PDF, {"Content-Type": "application/pdf"})[0], 400)
        self.assertEqual(self.raw("POST", url, b"%PD", {"Content-Type": "application/pdf"})[0], 400)
        self.assertEqual(self.raw("POST", url, PDF, {"Content-Type": "application/pdf", "Origin": "https://example.com"})[0], 403)
        self.assertEqual(self.raw("POST", "/api/notebooks/does-not-exist/files", PDF, {"Content-Type": "application/pdf"})[0], 404)
        self.assertEqual(os.listdir(f.parent), [name], "nothing else stored, no temporary files left")

        code, h, body = self.raw("GET", f"{url}/{name}")
        self.assertEqual((code, body), (200, PDF))
        self.assertEqual(h["Content-Type"], "application/pdf")
        self.assertEqual(h["Content-Length"], str(len(PDF)))
        self.assertEqual(h["Cache-Control"], "private, max-age=31536000, immutable")
        code, h, body = self.raw("GET", f"{url}/{name}", headers={"Range": "bytes=0-4"})
        self.assertEqual((code, body, h["Content-Range"]), (206, b"%PDF-", f"bytes 0-4/{len(PDF)}"))
        code, h, body = self.raw("GET", f"{url}/{name}", headers={"Range": "bytes=-7"})
        self.assertEqual((code, body), (206, PDF[-7:]))
        code, h, body = self.raw("GET", f"{url}/{name}", headers={"Range": f"bytes=100-"})
        self.assertEqual((code, body), (206, PDF[100:]))
        code, h, _ = self.raw("GET", f"{url}/{name}", headers={"Range": f"bytes={len(PDF)}-"})
        self.assertEqual((code, h["Content-Range"]), (416, f"bytes */{len(PDF)}"))
        self.assertEqual(self.raw("GET", f"{url}/{name}", headers={"Range": "bytes=9-3"})[::2], (200, PDF), "no valid range: all")
        code, h, body = self.raw("HEAD", f"{url}/{name}")
        self.assertEqual((code, h["Content-Length"], body), (200, str(len(PDF)), b""))
        for bad in ("0" * 20 + ".pdf", name.upper(), name[:-4] + ".json", "..%2Fnotebook.json", "../../notebook.json"):
            self.assertEqual(self.raw("GET", f"{url}/{bad}")[0], 404, bad)

    def test_refused_upload_keeps_connection_usable(self):
        slug, _ = self.make("Connection", [{"id": "p1"}])
        c = http.client.HTTPConnection("127.0.0.1", self.httpd.server_address[1], timeout=10)
        c.request("POST", f"/api/notebooks/{slug}/files", b"nope" * 100, {"Content-Type": "text/plain"})
        r = c.getresponse()
        self.assertEqual(r.status, 415)
        r.read()
        c.request("GET", "/api/status")
        self.assertEqual(c.getresponse().status, 200)
        c.close()

    def test_handwriting_export(self):
        slug, _ = self.make("Export", [{"id": "p1"}])
        url = f"/api/notebooks/{slug}/export"
        self.assertEqual(self.raw("GET", url)[0], 404)
        code, _, body = self.raw("POST", url, PDF, {"Content-Type": "application/pdf"})
        path = Path(json.loads(body)["path"])
        self.assertEqual((code, path), (200, (self.store.root / slug / f"{slug}-handwriting.pdf").absolute()))
        self.assertTrue(path.is_absolute())
        self.assertEqual(path.read_bytes(), PDF)
        code, _, body = self.raw("POST", url, PDF + b"new", {"Content-Type": "application/pdf"})
        self.assertEqual(path.read_bytes(), PDF + b"new", "replaced")
        code, h, body = self.raw("GET", url)
        self.assertEqual((code, body), (200, PDF + b"new"))
        self.assertEqual(h["Content-Disposition"], f'attachment; filename="{slug}-handwriting.pdf"')
        self.assertEqual(self.raw("POST", url, b"<html>", {"Content-Type": "application/pdf"})[0], 400)
        self.assertEqual(self.raw("POST", url, PDF, {"Content-Type": "application/json"})[0], 415)
        self.assertEqual(path.read_bytes(), PDF + b"new")
        self.assertEqual([f.name for f in path.parent.iterdir() if f.name.startswith(".")], [], "no temporary files left")

    # ---------------------------------------------------------------- search
    def test_search(self):
        ti, _ = self.make("Theoretische Informatik", [
            {"id": "p1", "title": "Endliche Automaten", "index": [
                {"t": "Ein endlicher Automat hat Zustände", "bb": [10, 20, 300, 40]},
                {"t": "Übergänge zwischen Zuständen", "bb": [10, 50, 300, 70]}]},
            {"id": "p2", "index": [{"t": "Kellerautomaten erkennen kontextfreie Sprachen", "bb": None},
                                   {"t": "Die Straße", "bb": [1, 2, 3]}],
             "bgIndex": [{"t": "Satz 3.1: Jede reguläre Sprache ist kontextfrei.", "bb": [0, 0, 595, 20]}]},
            {"id": "p3", "index": [{"t": "Atonaten mit Ausgabe", "bb": [5, 5, 50, 15]}, "broken", {"t": 5}]},
        ])
        la, _ = self.make("Lineare Algebra", [{"id": "q1", "index": [{"t": "Automaten auch hier", "bb": [1, 1, 2, 2]}]}])

        hits = self.search("Zustände", ti)
        self.assertEqual(hits[0], {"slug": ti, "notebook": "Theoretische Informatik", "page": 0, "pageId": "p1", "kind": "hand",
                                   "text": "Ein endlicher Automat hat Zustände", "bb": [10, 20, 300, 40], "score": hits[0]["score"]})
        self.assertIn("Übergänge zwischen Zuständen", [h["text"] for h in hits], "Zuständen: Zustände is its start")

        self.assertEqual([h["text"] for h in self.search("Kellerauto", ti)], ["Kellerautomaten erkennen kontextfreie Sprachen"])
        for q in ("ubergange", "uebergaenge", "ÜBERGÄNGE", "Ubergänge"):
            self.assertEqual([h["text"] for h in self.search(q, ti)], ["Übergänge zwischen Zuständen"], q)
        self.assertEqual([h["text"] for h in self.search("strasse", ti)], ["Die Straße"])
        self.assertEqual(self.search("strasse", ti)[0]["bb"], None, "a malformed box is left out")

        texts = [h["text"] for h in self.search("Atomaten", ti)]
        self.assertIn("Endliche Automaten", texts, "a typo in the query")
        self.assertIn("Atonaten mit Ausgabe", texts)
        texts = [h["text"] for h in self.search("Atonaten", ti)]
        self.assertIn("Endliche Automaten", texts, "the misread word as the query still finds the right one")
        self.assertEqual(texts[0], "Atonaten mit Ausgabe", "the exact one first")
        self.assertIn("Atonaten mit Ausgabe", [h["text"] for h in self.search("Automaten", ti)], "and the misread handwriting is found")

        hits = self.search("endlicher Automat", ti)
        self.assertEqual(hits[0]["text"], "Ein endlicher Automat hat Zustände")
        rev = self.search("Automat endlicher", ti)
        self.assertEqual(rev[0]["text"], "Ein endlicher Automat hat Zustände", "words in another order")
        self.assertLess(rev[0]["score"], hits[0]["score"], "the phrase as written scores higher")
        self.assertEqual(self.search("endlicher Fahrrad", ti), [], "every word must match")

        hits = self.search("Theoretische")
        self.assertEqual(hits[0], {"slug": ti, "notebook": "Theoretische Informatik", "page": None, "pageId": None, "kind": "title",
                                   "text": "Theoretische Informatik", "bb": None, "score": hits[0]["score"]})

        hits = self.search("kontextfrei", ti)
        self.assertEqual([(h["kind"], h["page"], h["pageId"]) for h in hits], [("pdf", 1, "p2"), ("hand", 1, "p2")])
        self.assertEqual(hits[0]["bb"], [0, 0, 595, 20])
        self.assertGreater(hits[0]["score"], hits[1]["score"], "the whole word before the start of a word")

        hits = self.search("Automaten", ti)
        scores = [h["score"] for h in hits]
        self.assertEqual(scores, sorted(scores, reverse=True))
        self.assertEqual((hits[0]["kind"], hits[0]["text"]), ("title", "Endliche Automaten"), "an exact title first")
        self.assertEqual(hits[-1]["text"], "Atonaten mit Ausgabe", "the typo last")

        self.assertEqual({h["slug"] for h in self.search("Automaten", la)}, {la})
        self.assertEqual({h["slug"] for h in self.search("Automaten")} >= {ti, la}, True)
        self.assertEqual(self.search(""), [])
        d = self.store.root / "old-and-searched"  # still one file: search converts it first
        d.mkdir()
        (d / "notebook.json").write_text(json.dumps({"title": "Old", "rev": 3, "pages": [{"id": "p1", "index": [{"t": "Pumpinglemma"}]}]}))
        self.assertEqual([(h["slug"], h["pageId"]) for h in self.search("pumping")], [("old-and-searched", "p1")])
        self.assertTrue((d / "pages" / "p1.json").is_file() and (d / "notebook.json.bak").is_file())
        self.assertEqual(self.search("  ,;  "), [])
        self.assertEqual(self.req("GET", "/api/search?q=x&slug=does-not-exist")[0], 404)

    def test_search_order_and_freshness(self):
        a, rev_a = self.make("Frisch A", [{"id": "p1", "index": [{"t": "Quarkteilchen eins"}]},
                                          {"id": "p2", "index": [{"t": "Quarkteilchen zwei"}]}])
        b, _ = self.make("Frisch B", [{"id": "p1", "index": [{"t": "Quarkteilchen drei"}]}])
        for slug, when in ((a, "2030-01-01T00:00:00+0000"), (b, "2020-01-01T00:00:00+0000")):
            f = self.store.root / slug / "notebook.json"
            meta = json.loads(f.read_text())
            meta["modified"] = when
            f.write_text(json.dumps(meta))
        self.assertEqual([(h["slug"], h["page"]) for h in self.search("Quarkteilchen")], [(a, 0), (a, 1), (b, 0)],
                         "same score: the notebook changed last first, then page order")
        long = "Vorspann " * 30 + "Neutrinomasse gemessen " + "Nachspann " * 30
        rev_a = json.loads((self.store.root / a / "notebook.json").read_text())["rev"]
        code, r = self.req("PUT", f"/api/notebooks/{a}", {"rev": rev_a, "meta": {"title": "Frisch A"}, "order": ["p2", "p1"],
                                                         "pages": {"p1": {"id": "p1", "index": [{"t": long}]}}})
        self.assertEqual(code, 200, r)
        self.assertEqual([h["text"] for h in self.search("Quarkteilchen", a)], ["Quarkteilchen zwei"], "a changed page is read again")
        hit = self.search("Neutrinomasse", a)[0]
        self.assertEqual((hit["page"], hit["pageId"]), (1, "p1"), "the new page order")
        self.assertTrue(hit["text"].startswith("…") and hit["text"].endswith("…"), hit["text"])
        self.assertIn("Neutrinomasse gemessen", hit["text"])
        self.assertLessEqual(len(hit["text"]), 125)
        self.assertEqual(self.search("Quarkteilchen drei"), [h for h in self.search("Quarkteilchen drei", b)])

    def test_status_and_static(self):
        code, s = self.req("GET", "/api/status")
        self.assertEqual(code, 200)
        self.assertEqual(s["models"]["text"]["state"], "ready")
        code, _ = self.req("GET", "/../server/app.py")
        self.assertEqual(code, 404)

    def test_notebook_roundtrip_and_conflict(self):
        code, nb = self.req("POST", "/api/notebooks", {"title": "Algorithms & Data Structures"})
        self.assertEqual(code, 201)
        slug = nb["slug"]
        self.assertEqual(slug, "algorithms-data-structures")
        nb["pages"][0]["strokes"].append({"id": 1, "pts": [[1, 2, 0.5], [3, 4, 0.5]]})
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"notebook": nb, "rev": nb["rev"], "tex": "\\documentclass{article}"})
        self.assertEqual((code, r["rev"]), (200, 2))
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"notebook": nb, "rev": 1})
        self.assertEqual(code, 409, "an old revision must not overwrite a newer one")
        self.assertEqual(r["error"], "This notebook was changed in another window.")
        code, got = self.req("GET", f"/api/notebooks/{slug}")
        self.assertEqual(got["pages"][0]["strokes"][0]["id"], 1)
        self.assertTrue((self.store.root / slug / f"{slug}.tex").is_file())
        code, lst = self.req("GET", "/api/notebooks")
        self.assertIn(slug, [n["slug"] for n in lst["notebooks"]])
        code, _ = self.req("DELETE", f"/api/notebooks/{slug}")
        self.assertEqual(code, 200)
        self.assertFalse((self.store.root / slug).exists())
        self.assertTrue(any((self.store.root / ".trash").iterdir()))

    def test_bad_requests(self):
        self.assertEqual(self.req("GET", "/api/notebooks/../../etc")[0], 404)
        self.assertEqual(self.req("POST", "/api/notebooks", {"title": "x"}, {"Origin": "https://example.com"})[0], 403)
        self.assertEqual(self.req("GET", "/api/status", None, {"Host": "attacker.example"})[0], 403)
        self.assertEqual(self.req("POST", "/api/recognize", {"kind": "line", "text": "data:image/png;base64,AAAA"})[0], 400)

    def test_router(self):
        png = tiny_png()
        code, r = self.req("POST", "/api/recognize", {"kind": "line", "text": png, "math": png})
        self.assertEqual(code, 200, r)
        self.assertEqual((r["model"], r["latex"]), ("math", "$q^{1}$"), "a formula: the math model's reading wins")
        self.math.calls.clear()
        code, r = self.req("POST", "/api/recognize", {"kind": "line", "text": png})
        self.assertEqual((r["model"], r["latex"]), ("text", "$x ^ 2$"), "no math image: only the text model")
        self.assertEqual(self.math.calls, [])
        self.math.calls.clear()
        code, r = self.req("POST", "/api/recognize", {"kind": "code", "text": png, "math": png})
        self.assertEqual(r["latex"], "x = 1")
        self.assertEqual(self.math.calls, [], "code never goes to the math model")
        code, r = self.req("POST", "/api/recognize", {"kind": "label", "text": png, "math": png})
        self.assertEqual((r["latex"], r["model"], r.get("cached")), ("$q_1$", "text", None), "q_1 vs q^{1}: the usual reading")
        code, r = self.req("POST", "/api/recognize", {"kind": "label", "text": png, "math": png})
        self.assertTrue(r["cached"])
        code, r = self.req("POST", "/api/recognize", {"kind": "cell", "text": png, "math": png, "mode": "math"})
        self.assertEqual((r["model"], r["latex"]), ("math", "$q^{1}$"), "the user said: a formula")
        code, r = self.req("POST", "/api/recognize", {"kind": "line", "text": png, "math": png, "mode": "text"})
        self.assertEqual((r["model"], r["latex"]), ("text", "$x ^ 2$"), "the user said: text")
        sys_msg = self.text.calls[-1]["messages"][0]
        self.assertEqual(sys_msg["role"], "system")
        self.assertIn("mostly English", sys_msg["content"], "no lang: English")
        code, r = self.req("POST", "/api/recognize", {"kind": "line", "text": png, "lang": "de"})
        self.assertEqual(code, 200, r)
        self.assertIn("mostly German", self.text.calls[-1]["messages"][0]["content"])

    @unittest.skipUnless(export.engine_name(), "no TeX installed")
    def test_pdf(self):
        _, nb = self.req("POST", "/api/notebooks", {"title": "PDF"})
        tex = "\\documentclass{article}\\begin{document}Hello $x^2$\\end{document}\n"
        code, r = self.req("POST", f"/api/notebooks/{nb['slug']}/pdf", {"tex": tex})
        self.assertEqual(code, 200, r)
        code, pdf = self.req("GET", f"/api/notebooks/{nb['slug']}/pdf")
        self.assertTrue(pdf.startswith(b"%PDF"))
        code, r = self.req("POST", f"/api/notebooks/{nb['slug']}/pdf", {"tex": "\\documentclass{article}\\begin{document}\\undefinedcmd\\end{document}"})
        self.assertEqual(code, 422)
        self.assertIn("Undefined control sequence", r["log"])


class GermanNamesTest(unittest.TestCase):
    """Names from the German version that people may still have on disk, in their config or in their habits."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="kladde-test-"))
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_old_deleted_folder_is_renamed_on_start(self):
        root = self.tmp / "Kladde"
        slug = Store(root).create("Old pages")["slug"]
        old, new = root / slug / "pages" / ".geloescht", root / slug / "pages" / ".deleted"
        old.mkdir()
        (old / "a.json").write_text('{"id": "a"}')
        (old / "a.2.json").write_text('{"id": "a", "n": 2}')
        Store(root)
        self.assertFalse(old.exists())
        self.assertEqual(sorted(f.name for f in new.iterdir()), ["a.2.json", "a.json"])
        self.assertEqual(json.loads((new / "a.2.json").read_text())["n"], 2)

    def test_old_deleted_pages_are_merged_without_overwriting(self):
        store = Store(self.tmp / "Kladde")
        nb = store.create("Both folders")
        pdir = store.root / nb["slug"] / "pages"
        old, new = pdir / ".geloescht", pdir / ".deleted"
        old.mkdir()
        new.mkdir()
        for name, text in (("a.json", "old 1"), ("a.2.json", "old 2"), ("b.json", "old b"), ("notes.txt", "mine")):
            (old / name).write_text(text)
        (new / "a.json").write_text("new 1")
        store.save(nb["slug"], nb["rev"], {"title": "x"}, ["q1"], {"q1": {"id": "q1"}})  # p1 goes too
        got = {f.name: f.read_text() for f in new.iterdir()}
        self.assertEqual({k: v for k, v in got.items() if k != "p1.json"},
                         {"a.json": "new 1", "a.2.json": "old 1", "a.3.json": "old 2", "b.json": "old b"})
        self.assertEqual(json.loads(got["p1.json"])["id"], "p1")
        self.assertEqual([f.name for f in old.iterdir()], ["notes.txt"], "anything else stays where it was")

    def test_old_trash_is_renamed_or_merged(self):
        root = self.tmp / "Kladde"
        (root / ".papierkorb" / "old-notes-20260101-120000").mkdir(parents=True)
        Store(root)
        self.assertFalse((root / ".papierkorb").exists())
        self.assertTrue((root / ".trash" / "old-notes-20260101-120000").is_dir())
        (root / ".papierkorb" / "second-20260102-120000").mkdir(parents=True)
        (root / ".papierkorb" / "old-notes-20260101-120000").mkdir()
        Store(root)
        self.assertEqual(sorted(p.name for p in (root / ".trash").iterdir()), ["old-notes-20260101-120000", "second-20260102-120000"])
        self.assertEqual([p.name for p in (root / ".papierkorb").iterdir()], ["old-notes-20260101-120000"], "a name already in .trash stays put")

    def test_old_handwriting_export_is_renamed(self):
        store = Store(self.tmp / "Kladde")
        slug = store.create("Exported")["slug"]
        old = store.root / slug / f"{slug}-handschrift.pdf"
        old.write_bytes(b"%PDF-1.4 old")
        p = store.export_path(slug)
        self.assertEqual(p.name, f"{slug}-handwriting.pdf")
        self.assertEqual(p.read_bytes(), b"%PDF-1.4 old")
        self.assertFalse(old.exists())
        old.write_bytes(b"%PDF-1.4 stale")  # both there: a new export replaces the new name and drops the old
        tmp = store.root / slug / "tmp.pdf"
        tmp.write_bytes(b"%PDF-1.4 new")
        self.assertEqual(store.put_export(slug, tmp).read_bytes(), b"%PDF-1.4 new")
        self.assertFalse(old.exists())

    def test_small_models_old_name(self):
        ap = kladde.parser()
        self.assertTrue(ap.parse_args(["--small"]).small)
        self.assertTrue(ap.parse_args(["--klein", "check"]).small)
        self.assertEqual(ap.parse_args(["--size", "klein"]).size, "small")
        self.assertEqual(ap.parse_args(["--size", "small"]).size, "small")
        self.assertNotIn("klein", ap.format_help(), "the old name works but is not shown")
        conf = self.tmp / "config"
        (conf / "config.json").parent.mkdir()
        (conf / "config.json").write_text(json.dumps({"size": "klein", "port": 9000}))
        with mock.patch.object(kladde, "XDG_CONFIG", conf), mock.patch.object(kladde, "CONFIG_FILE", conf / "config.json"):
            cfg = kladde.load_config()
            self.assertEqual((cfg["size"], cfg["port"]), ("small", 9000))
            self.assertEqual(kladde.model_paths(cfg, "text")[0].name, "Qwen3VL-2B-Instruct-Q4_K_M.gguf")
            kladde.save_config(cfg)
        self.assertEqual(json.loads((conf / "config.json").read_text()), {"size": "small", "port": 9000})

    def test_window_profile_keeps_its_state(self):
        base = self.tmp / "share"
        (base / "fenster" / "Default").mkdir(parents=True)
        (base / "fenster" / "Default" / "Preferences").write_text("{}")
        self.assertEqual(kladde.window_profile(base), base / "window")
        self.assertTrue((base / "window" / "Default" / "Preferences").is_file())
        self.assertFalse((base / "fenster").exists())
        (base / "fenster").mkdir()
        self.assertEqual(kladde.window_profile(base), base / "window", "both there: the new one")
        self.assertTrue((base / "fenster").is_dir())
        busy = self.tmp / "busy"
        (busy / "fenster").mkdir(parents=True)
        os.symlink("host-1234", busy / "fenster" / "SingletonLock")
        self.assertEqual(kladde.window_profile(busy), busy / "fenster", "still open in a window: used as it is")
        self.assertFalse((busy / "window").exists())
        fresh = self.tmp / "fresh"
        self.assertEqual(kladde.window_profile(fresh), fresh / "window")
        self.assertTrue((fresh / "window").is_dir())


if __name__ == "__main__":
    unittest.main()
