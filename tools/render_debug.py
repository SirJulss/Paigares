"""Draw strokes and the units analyze() found to a PNG, for eyeballing the analysis.

    node tools/dump.mjs > /tmp/page.json && python3 tools/render_debug.py /tmp/page.json /tmp/page.png
"""
import json
import sys

from PIL import Image, ImageDraw

COLORS = {"text": (40, 110, 220), "table": (220, 120, 20), "graph": (30, 160, 80), "sketch": (170, 60, 190), "rule": (120, 120, 120)}


def main(src: str, dst: str, scale: float = 1.0) -> None:
    data = json.load(open(src))
    strokes, units = data["strokes"], data["units"]
    h = max(max(p[1] for p in s["pts"]) for s in strokes) + 40
    im = Image.new("RGB", (int(1000 * scale), int(h * scale)), "white")
    d = ImageDraw.Draw(im)
    for u in units:
        c = COLORS.get(u["type"], (0, 0, 0))
        b = [v * scale for v in u["box"]]
        d.rectangle([b[0] - 4, b[1] - 4, b[2] + 4, b[3] + 4], outline=c, width=2)
        d.text((b[0] - 2, b[1] - 16), u["type"] + (" " + u.get("info", "") if u.get("info") else ""), fill=c)
    for s in strokes:
        pts = [(p[0] * scale, p[1] * scale) for p in s["pts"]]
        if len(pts) > 1:
            d.line(pts, fill=(0, 0, 0), width=2, joint="curve")
    im.save(dst)
    print(dst, im.size)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
