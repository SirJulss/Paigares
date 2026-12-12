"""Server tests with a stand-in for llama-server, so they run without the models.

    python3 -m unittest discover -s tests -p 'test_*.py'
"""
import base64
import io
import json
import shutil
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from server import export  # noqa: E402
from server.app import App, serve  # noqa: E402
from server.cleanup import clean_reading, math_only, segments  # noqa: E402
from server.models import Model  # noqa: E402
from server.recognize import Recognizer  # noqa: E402
from server.store import Store, slugify  # noqa: E402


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
        self.assertEqual(clean_reading("```\nStartzustand $q_0 \\in Q$\n```"), "Startzustand $q_0 \\in Q$")
        self.assertEqual(clean_reading("NONE"), "")
        self.assertEqual(clean_reading("\\frac{a}{b}"), "$\\frac{a}{b}$")
        self.assertEqual(clean_reading("Es gilt \\delta(q,a) = p für alle"), "Es gilt $\\delta(q,a) = p$ für alle")
        self.assertEqual(clean_reading("$0$"), "0")
        self.assertEqual(clean_reading("Transcription: \"Hallo\""), "Hallo")
        self.assertEqual(clean_reading("for (int i = 0; i < n; i++) {", "code"), "for (int i = 0; i < n; i++) {")
        self.assertEqual(math_only("$x^2$."), "x^2")
        self.assertIsNone(math_only("a $x$"))
        self.assertEqual(segments("a \\$ b"), [(False, "a \\$ b")])
        self.assertEqual(slugify("Theoretische Informatik: Übung 3"), "theoretische-informatik-uebung-3")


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

    def test_status_and_static(self):
        code, s = self.req("GET", "/api/status")
        self.assertEqual(code, 200)
        self.assertEqual(s["models"]["text"]["state"], "ready")
        code, _ = self.req("GET", "/../server/app.py")
        self.assertEqual(code, 404)

    def test_notebook_roundtrip_and_conflict(self):
        code, nb = self.req("POST", "/api/notebooks", {"title": "Algorithmen & Datenstrukturen"})
        self.assertEqual(code, 201)
        slug = nb["slug"]
        self.assertEqual(slug, "algorithmen-datenstrukturen")
        nb["pages"][0]["strokes"].append({"id": 1, "pts": [[1, 2, 0.5], [3, 4, 0.5]]})
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"notebook": nb, "rev": nb["rev"], "tex": "\\documentclass{article}"})
        self.assertEqual((code, r["rev"]), (200, 2))
        code, r = self.req("PUT", f"/api/notebooks/{slug}", {"notebook": nb, "rev": 1})
        self.assertEqual(code, 409, "an old revision must not overwrite a newer one")
        code, got = self.req("GET", f"/api/notebooks/{slug}")
        self.assertEqual(got["pages"][0]["strokes"][0]["id"], 1)
        self.assertTrue((self.store.root / slug / f"{slug}.tex").is_file())
        code, lst = self.req("GET", "/api/notebooks")
        self.assertIn(slug, [n["slug"] for n in lst["notebooks"]])
        code, _ = self.req("DELETE", f"/api/notebooks/{slug}")
        self.assertEqual(code, 200)
        self.assertFalse((self.store.root / slug).exists())
        self.assertTrue(any((self.store.root / ".papierkorb").iterdir()))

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
        self.assertIn("German", sys_msg["content"])

    @unittest.skipUnless(export.engine_name(), "no TeX installed")
    def test_pdf(self):
        _, nb = self.req("POST", "/api/notebooks", {"title": "PDF"})
        tex = "\\documentclass{article}\\begin{document}Hallo $x^2$\\end{document}\n"
        code, r = self.req("POST", f"/api/notebooks/{nb['slug']}/pdf", {"tex": tex})
        self.assertEqual(code, 200, r)
        code, pdf = self.req("GET", f"/api/notebooks/{nb['slug']}/pdf")
        self.assertTrue(pdf.startswith(b"%PDF"))
        code, r = self.req("POST", f"/api/notebooks/{nb['slug']}/pdf", {"tex": "\\documentclass{article}\\begin{document}\\undefinedcmd\\end{document}"})
        self.assertEqual(code, 422)
        self.assertIn("Undefined control sequence", r["log"])


if __name__ == "__main__":
    unittest.main()
