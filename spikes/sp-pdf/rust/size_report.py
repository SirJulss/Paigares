"""SP-PDF size report for the size-probe binaries in out/size/<profile>/<variant>.

For each binary: size, gzip -9 and xz -9 sizes (proxy for an installer that compresses), growth
against the `base` binary of the same profile, and which third-party data from typst-assets and
which fonts are actually inside (found by searching the binary for 512-byte chunks of each asset
file, or for distinctive strings of the generated HTML data).
Usage: python3 -I size_report.py <sp-pdf dir> <typst-assets dir> > out/size/report.json
"""
import gzip, json, lzma, os, sys

root, assets = sys.argv[1], sys.argv[2]
sizedir = os.path.join(root, "out", "size")

def chunk(path):
    data = open(path, "rb").read()
    mid = len(data) // 2
    return data[mid:mid + 512] if len(data) > 1024 else data

markers = {
    "Foxit PDF standard fonts (PDFium, BSD-3-Clause)": ("bytes", chunk(os.path.join(assets, "files/fonts/FoxitSans.pfb"))),
    "ICC CMYK-to-XYZ profile (CC0-1.0)": ("bytes", chunk(os.path.join(assets, "files/icc/CMYK-to-XYZ.icc"))),
    "ICC sRGB-v4 profile (CC0-1.0)": ("bytes", open(os.path.join(assets, "files/icc/sRGB-v4.icc"), "rb").read()[128:400]),
    "ICU CJ segmentation data (Unicode-3.0)": ("bytes", chunk(os.path.join(assets, "files/icu/icu_cj_segment.postcard"))),
    "HTML element data from WHATWG (CC-BY-4.0 / BSD-3-Clause)": ("bytes", b"Self-contained syndicatable or reusable composition."),
    "HTML data from W3C WAI-ARIA 1.1 (W3C Document License)": ("bytes", b"aria-activedescendant"),
    "HTML data from W3C Referrer Policy (W3C Document License)": ("bytes", b"no-referrer-when-downgrade"),
    "font NewCM10-Regular.otf (GPL-3.0-or-later + FE + DE)": ("bytes", chunk(os.path.join(root, "fonts/typst-assets-0.15.1/NewCM10-Regular.otf"))),
    "font NewCM10-Bold.otf (GUST)": ("bytes", chunk(os.path.join(root, "fonts/typst-assets-0.15.1/NewCM10-Bold.otf"))),
    "font NewCMMath-Regular.otf (GUST)": ("bytes", chunk(os.path.join(root, "fonts/typst-assets-0.15.1/NewCMMath-Regular.otf"))),
    "font AtkinsonHyperlegibleMono-Regular.otf (OFL-1.1)": ("bytes", chunk(os.path.join(root, "fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Regular.otf"))),
    "font DejaVuSansMono.ttf (typst-assets 'fonts' feature)": ("bytes", chunk(os.path.join(assets, "files/fonts/DejaVuSansMono.ttf"))),
    "font LibertinusSerif-Regular.otf (typst-assets 'fonts' feature)": ("bytes", chunk(os.path.join(assets, "files/fonts/LibertinusSerif-Regular.otf"))),
}

report = {}
for prof in sorted(os.listdir(sizedir)):
    pdir = os.path.join(sizedir, prof)
    if not os.path.isdir(pdir):
        continue
    entries = {}
    for name in sorted(os.listdir(pdir)):
        path = os.path.join(pdir, name)
        data = open(path, "rb").read()
        entries[name] = {
            "bytes": len(data),
            "MiB": round(len(data) / 2**20, 3),
            "gzip9_bytes": len(gzip.compress(data, 9)),
            "xz9_bytes": len(lzma.compress(data, preset=9)),
            "contains": {k: (v in data) for k, (_, v) in markers.items()},
        }
    base = entries.get("base")
    for name, e in entries.items():
        if base:
            e["growth_bytes"] = e["bytes"] - base["bytes"]
            e["growth_MiB"] = round((e["bytes"] - base["bytes"]) / 2**20, 3)
            e["growth_MB"] = round((e["bytes"] - base["bytes"]) / 1e6, 3)
            e["growth_xz9_MB"] = round((e["xz9_bytes"] - base["xz9_bytes"]) / 1e6, 3)
            e["growth_gzip9_MB"] = round((e["gzip9_bytes"] - base["gzip9_bytes"]) / 1e6, 3)
    report[prof] = entries
fonts_total = sum(os.path.getsize(os.path.join(root, p)) for p in [
    "fonts/typst-assets-0.15.1/NewCM10-Regular.otf", "fonts/typst-assets-0.15.1/NewCM10-Bold.otf",
    "fonts/typst-assets-0.15.1/NewCM10-Italic.otf", "fonts/typst-assets-0.15.1/NewCM10-BoldItalic.otf",
    "fonts/typst-assets-0.15.1/NewCMMath-Regular.otf",
    "fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Regular.otf",
    "fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Bold.otf",
    "fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Italic.otf",
    "fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-BoldItalic.otf"])
report["embedded_font_files_total_bytes"] = fonts_total
json.dump(report, sys.stdout, indent=1)
