"""Read every piece of a demo page with the real models and print what came back.

    node tools/pieces.mjs 7 > /tmp/p.json && python3 tools/render_pieces.py /tmp/p.json /tmp/pieces
    python3 tools/eval_pieces.py /tmp/p.json /tmp/pieces [text_port] [math_port] [lang: en or de]
"""
import base64
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from server.models import Model  # noqa: E402
from server.recognize import Recognizer  # noqa: E402


def main(src, imgs, tport=8781, mport=8782, lang="en"):
    data = json.load(open(src))
    mk = lambda role, port: Model(role, Path("x"), Path("x"), int(port), None, Path("/dev/null"), state="ready")
    rec = Recognizer(mk("text", tport), mk("math", mport))
    total = 0
    for i, p in enumerate(data["pieces"]):
        png = {k: base64.b64encode((Path(imgs) / f"{i:02d}-{p['kind']}-{k}.png").read_bytes()).decode() for k in ("text", "math")}
        r = rec.read(p["kind"], png["text"], png["math"], lang)
        total += r["ms"]
        extra = f"  [text said {r['raw']['text']!r}]" if r["model"] == "math" else ""
        print(f"{i:2d} {p['kind']:5s} {r['ms']:5d} ms  {r['model']:4s}  {r['latex']}{extra}", flush=True)
    print(f"total {total / 1000:.1f} s for {len(data['pieces'])} pieces")


if __name__ == "__main__":
    main(*sys.argv[1:])
