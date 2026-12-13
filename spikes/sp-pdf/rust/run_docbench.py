"""Runs the release docbench N times per layout, each run a fresh process, and records the load
average (/proc/loadavg) before and after every run. Writes out/docbench/runs.json.
Usage: python3 -I run_docbench.py <sp-pdf dir> [runs=5] [iters=5]"""
import json, subprocess, sys, os, time

root = sys.argv[1]
runs = int(sys.argv[2]) if len(sys.argv) > 2 else 5
iters = int(sys.argv[3]) if len(sys.argv) > 3 else 5
F = f"{root}/fonts/typst-assets-0.15.1"
A = f"{root}/fonts/atkinson-hyperlegible-mono"
fonts = [f"{F}/NewCM10-Regular.otf", f"{F}/NewCM10-Bold.otf", f"{F}/NewCM10-Italic.otf", f"{F}/NewCM10-BoldItalic.otf",
         f"{F}/NewCMMath-Regular.otf", f"{A}/AtkinsonHyperlegibleMono-Regular.otf", f"{A}/AtkinsonHyperlegibleMono-Bold.otf",
         f"{A}/AtkinsonHyperlegibleMono-Italic.otf", f"{A}/AtkinsonHyperlegibleMono-BoldItalic.otf"]
os.makedirs(f"{root}/out/docbench", exist_ok=True)
loadavg = lambda: open("/proc/loadavg").read().split()[:3]
out = []
configs = [("files", None), ("single", None), ("files", "0")]
for layout, cpus in configs:
    for k in range(1, runs + 1):
        cmd = (["taskset", "-c", cpus] if cpus else []) + [f"{root}/rust/target/release/docbench", "--root", f"{root}/typst-root", "--corpus", f"{root}/corpus/corpus.jsonl",
               "--iters", str(iters), "--layout", layout]
        for f in fonts:
            cmd += ["--font", f]
        if k == 1 and not cpus:
            cmd += ["--pdf-out", f"{root}/out/docbench/lecture-{layout}.pdf"]
        before = loadavg()
        t = time.time()
        p = subprocess.run(cmd, capture_output=True, text=True, check=True)
        wall = time.time() - t
        after = loadavg()
        rec = json.loads(p.stdout.strip().splitlines()[-1])
        rec.update({"run": k, "cpus": cpus or "all (4)", "loadavg_before": before, "loadavg_after": after, "wall_s": round(wall, 3),
                    "cmd": " ".join((["taskset", "-c", cpus] if cpus else []) + ["docbench", "--layout", layout, "--iters", str(iters), "..."])})
        out.append(rec)
        print(layout, cpus or "all", k, "cold", round(rec["cold_total_ms"], 1), "warm", round(rec["warm_total_median_ms"], 1),
              "change", round(rec["change_total_median_ms"], 1), "load", before, "->", after, flush=True)
json.dump(out, open(f"{root}/out/docbench/runs.json", "w"), indent=1)
