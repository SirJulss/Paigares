"""Read every piece of a demo page with the real models and print what came back.

    node tools/pieces.mjs 7 > /tmp/p.json && python3 tools/render_pieces.py /tmp/p.json /tmp/pieces
    paigares --no-window --port 8790 &
    python3 tools/eval_pieces.py /tmp/p.json /tmp/pieces [http://127.0.0.1:8790] [lang: en or de]

Each piece goes to the running server's /api/recognize, past its cache.
"""
import base64
import json
import sys
import urllib.request
from pathlib import Path


def read(url, kind, text_png, math_png, lang):
    body = json.dumps({"kind": kind, "text": text_png, "math": math_png, "lang": lang, "fresh": True}).encode()
    req = urllib.request.Request(f"{url}/api/recognize", body, {"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=600) as r:
        return json.load(r)


def main(src, imgs, url="http://127.0.0.1:8765", lang="en"):
    url = url.rstrip("/")
    data = json.load(open(src))
    total = 0
    for i, p in enumerate(data["pieces"]):
        png = {k: base64.b64encode((Path(imgs) / f"{i:02d}-{p['kind']}-{k}.png").read_bytes()).decode() for k in ("text", "math")}
        r = read(url, p["kind"], png["text"], png["math"], lang)
        total += r["ms"]
        said = r.get("raw", {}).get("text")
        extra = f"  [text said {said!r}]" if r["model"] == "math" and said is not None else ""
        print(f"{i:2d} {p['kind']:5s} {r['ms']:5d} ms  {r['model']:4s}  {r['latex']}{extra}", flush=True)
    print(f"total {total / 1000:.1f} s for {len(data['pieces'])} pieces")


if __name__ == "__main__":
    main(*sys.argv[1:])
