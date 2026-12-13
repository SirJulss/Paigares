"""SP-PDF: summarises a formula run (results.jsonl) against the corpus.

Usage: python3 -I analyse.py <sp-pdf dir> <formulas out dir> [coarse.json] > summary.json
Prints a JSON document with rates per variant and corpus part, failure classes with examples,
the Rust-crate vs WASM-plugin parity check, conversion/compile speed and the constructs that
MiTeX drops silently although the formula compiles.
"""
import json, re, sys, statistics, collections

root, fout = sys.argv[1], sys.argv[2]
coarse_path = sys.argv[3] if len(sys.argv) > 3 else None

corpus = {}
for l in open(f"{root}/corpus/corpus.jsonl", encoding="utf-8"):
    r = json.loads(l)
    corpus[r["id"]] = r
res = [json.loads(l) for l in open(f"{fout}/results.jsonl", encoding="utf-8")]
by = {(r["id"], r["variant"]): r for r in res}
variants = sorted({r["variant"] for r in res})
parts = ["katex-ss", "kladde-0.3", "own"]

def ok(r):
    return bool(r.get("compile_ok"))

out = {"variants": {}, "classes": {}, "parity": None, "speed": {}, "mitex_silent_loss": {}, "own_known_approximations": {}}

for v in variants:
    rs = [r for r in res if r["variant"] == v]
    d = {}
    for p in parts + ["realistic (0.3 + own)", "all"]:
        if p == "all":
            sel = rs
        elif p.startswith("realistic"):
            sel = [r for r in rs if r["part"] in ("kladde-0.3", "own")]
        else:
            sel = [r for r in rs if r["part"] == p]
        n = len(sel)
        conv = sum(1 for r in sel if r.get("convert_ok") in (True, None))
        comp = sum(1 for r in sel if ok(r))
        d[p] = {"n": n, "converted": conv, "compiled": comp, "compiled_pct": round(100 * comp / n, 2) if n else None}
    out["variants"][v] = d

def classify(r):
    ce = r.get("convert_error")
    if r.get("convert_ok") is False:
        m = re.search(r"unknown (command|environment): (\\?[A-Za-z*@]+)", ce or "")
        if m:
            return f"converter: unknown {m.group(1)}", m.group(2)
        return "converter: other error", (ce or "")[:80]
    e = r.get("compile_error") or ""
    m = re.match(r"unknown variable: (\w+)", e)
    if m:
        return "typst: unknown variable (renamed or removed symbol)", m.group(1)
    if e.startswith("unknown symbol modifier"):
        return "typst: unknown symbol modifier (renamed variant)", ""
    if "panic" in e:
        return "panic", e
    return "typst: other error", e[:80]

for v in variants:
    cl = collections.defaultdict(lambda: {"count": 0, "by_part": collections.Counter(), "details": collections.Counter(), "examples": []})
    for r in res:
        if r["variant"] != v or ok(r):
            continue
        k, detail = classify(r)
        c = cl[k]
        c["count"] += 1
        c["by_part"][r["part"]] += 1
        if detail:
            c["details"][detail] += 1
        if len(c["examples"]) < 4:
            c["examples"].append({"id": r["id"], "latex": corpus[r["id"]]["latex"][:100], "error": (r.get("convert_error") or r.get("compile_error") or "")[:140]})
    out["classes"][v] = {k: {"count": c["count"], "by_part": dict(c["by_part"]), "details": dict(c["details"].most_common(40)), "examples": c["examples"]} for k, c in sorted(cl.items(), key=lambda kv: -kv[1]["count"])}

# Parity: Rust crate conversion + patched scope vs the official package's WASM plugin (patched the same way).
if "clean" in variants and "package-clean" in variants:
    same = diff = only = 0
    for (i, v), r in by.items():
        if v != "clean":
            continue
        p = by.get((i, "package-clean"))
        if ok(r) and p and ok(p):
            if r["svg_hash"] == p["svg_hash"]:
                same += 1
            else:
                diff += 1
        elif ok(r) != (p is not None and ok(p)):
            only += 1
    out["parity"] = {"identical_svg": same, "different_svg": diff, "compiled_in_only_one": only}

def stats(xs):
    xs = sorted(xs)
    if not xs:
        return None
    return {"n": len(xs), "sum": round(sum(xs), 3), "median": round(statistics.median(xs), 4), "p95": round(xs[int(0.95 * (len(xs) - 1))], 4), "max": round(xs[-1], 4)}

for v in variants:
    rs = [r for r in res if r["variant"] == v]
    out["speed"][v] = {
        "convert_us": stats([r["convert_us"] for r in rs if r.get("convert_us") is not None and r.get("convert_ok") is not False]),
        "compile_ms": stats([r["compile_ms"] for r in rs if r.get("compile_ms") is not None]),
    }

# Constructs MiTeX 0.2.4's scope drops or changes although the formula compiles.
def colspec(latex):
    return re.findall(r"\\begin\{array\}\{([^}]*)\}", latex)

checks = {
    "\\hline / \\hdashline rules (MiTeX: hline is an ignored symbol)": lambda t: "\\hline" in t or "\\hdashline" in t,
    "vertical rules in an array column spec, e.g. {ccc|c} (MiTeX filters '|')": lambda t: any("|" in c or ":" in c for c in colspec(t)),
    "mixed column alignment, e.g. {rrr|l} (MiTeX aligns all columns like the first)": lambda t: any(len(set(ch for ch in c if ch in "lcr")) > 1 for c in colspec(t)),
    "\\tag{...} (MiTeX ignores it)": lambda t: "\\tag" in t,
    "decimal comma {,} (MiTeX keeps punctuation spacing: '1, 5')": lambda t: "{,}" in t,
}
if "clean" in variants:
    for name, f in checks.items():
        ids = [i for (i, v), r in by.items() if v == "clean" and ok(r) and f(corpus[i]["latex"])]
        out["mitex_silent_loss"][name] = {"compiled_formulas_affected": len(ids), "by_part": dict(collections.Counter(corpus[i]["part"] for i in ids)), "examples": ids[:6]}

own_checks = {
    "numbered environments align/equation/gather without \\tag: KaTeX numbers them, the converter does not": lambda t: re.search(r"\\begin\{(align|equation|gather|alignat)\}", t) is not None,
    "\\tag: placed 2em after the formula, not at the right margin": lambda t: "\\tag" in t,
    "approximated KaTeX extras (\\phase, \\angl, \\raisebox, \\llap/\\rlap/\\clap, \\genfrac, \\mathchoice, \\includegraphics, colours)": lambda t: re.search(r"\\(phase|angl|raisebox|m?a?t?h?[lrc]lap|genfrac|mathchoice|includegraphics|color|textcolor|colorbox|fcolorbox|red|blue|green)\b", t) is not None,
}
if "own" in variants:
    for name, f in own_checks.items():
        ids = [i for (i, v), r in by.items() if v == "own" and ok(r) and f(corpus[i]["latex"])]
        out["own_known_approximations"][name] = {"compiled_formulas_affected": len(ids), "by_part": dict(collections.Counter(corpus[i]["part"] for i in ids)), "examples": ids[:6]}

if coarse_path:
    co = json.load(open(coarse_path, encoding="utf-8"))
    cs = {"rows": len(co), "levels": dict(collections.Counter(str(r["level"]) for r in co))}
    for v in ("own", "clean"):
        w = [r["variants"][v]["wratio"] for r in co if r["variants"].get(v, {}).get("ok") and "wratio" in r["variants"][v]]
        a = [r["variants"][v]["ratio"] for r in co if r["variants"].get(v, {}).get("ok") and "ratio" in r["variants"][v]]
        cs[v] = {
            "outputs": len(w),
            "width_ratio_median": round(statistics.median(w), 3) if w else None,
            "width_within_0.8_1.25": sum(1 for x in w if 0.8 <= x <= 1.25),
            "aspect_within_factor_1.5": sum(1 for x in a if 1 / 1.5 <= x <= 1.5),
            "missing": sum(1 for r in co if not r["variants"].get(v, {}).get("ok")),
        }
    out["coarse_check"] = cs

json.dump(out, sys.stdout, ensure_ascii=False, indent=1)
