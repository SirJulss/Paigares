"""Render the pieces dumped by tools/pieces.mjs to PNG files, the way the app's canvas does.

    node tools/pieces.mjs 7 > /tmp/p.json && python3 tools/render_pieces.py /tmp/p.json /tmp/pieces/
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw


def render(strokes, f, scale=4):
    """Supersampled, then reduced: close to the browser's antialiased canvas."""
    im = Image.new("L", (f["w"] * scale, f["h"] * scale), 255)
    d = ImageDraw.Draw(im)
    lw = f["lw"] * scale
    for s in strokes:
        q = [((x - f["ox"]) * f["k"] * scale, (y - f["oy"]) * f["k"] * scale) for x, y in s]
        if len(q) > 1:
            d.line(q, fill=0, width=max(1, round(lw)), joint="curve")
        r = lw / 2
        for x, y in (q[0], q[-1]):
            d.ellipse([x - r, y - r, x + r, y + r], fill=0)
    return im.resize((f["w"], f["h"]), Image.LANCZOS)


def main(src, dst):
    data = json.load(open(src))
    out = Path(dst)
    out.mkdir(parents=True, exist_ok=True)
    for i, p in enumerate(data["pieces"]):
        for kind in ("text", "math"):
            render(p["strokes"], p["frames"][kind]).save(out / f"{i:02d}-{p['kind']}-{kind}.png")
    print(len(data["pieces"]), "pieces ->", out)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
