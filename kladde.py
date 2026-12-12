#!/usr/bin/env python3
"""Kladde: handwritten notes -> LaTeX, locally on your computer.

    python3 kladde.py              # starts Kladde in its own window
    python3 kladde.py setup        # downloads the recognition models (once, ~5 GB; --small: ~3 GB)
    python3 kladde.py check        # shows what was found and what is missing

Options: --port N, --no-window, --data DIR (notebooks, default ~/Kladde), --models DIR,
--llama-server PATH, --size standard|small, --no-math (text model only, saves memory),
--cpu (do not use the GPU).
"""
from __future__ import annotations

import argparse
import json
import os
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
import urllib.request
import webbrowser
from pathlib import Path

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from server import export  # noqa: E402
from server.app import App, serve  # noqa: E402
from server.models import MODEL_SETS, SIZE_ALIASES, Model, files_for, find_llama_server  # noqa: E402
from server.recognize import Recognizer  # noqa: E402
from server.store import Store  # noqa: E402

VERSION = "0.1.0"
XDG_DATA = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share") / "kladde"
XDG_CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config") / "kladde"
CONFIG_FILE = XDG_CONFIG / "config.json"
DEFAULTS = {
    "port": 8765, "text_port": 8781, "math_port": 8782, "size": "standard", "math": True,
    "data": str(Path.home() / "Kladde"), "models": str(XDG_DATA / "models"), "llama_server": None,
    "gpu": True, "llama_args": [],
}


def size_name(size: str) -> str:
    """A model set's name; the German version's names ("klein") still work."""
    return SIZE_ALIASES.get(size, size)


def load_config() -> dict:
    cfg = dict(DEFAULTS)
    try:
        cfg.update(json.loads(CONFIG_FILE.read_text()))
    except (OSError, ValueError):
        pass
    if isinstance(cfg.get("size"), str):
        cfg["size"] = size_name(cfg["size"])  # written as the new name on the next save
    return cfg


def save_config(cfg: dict) -> None:
    XDG_CONFIG.mkdir(parents=True, exist_ok=True)
    CONFIG_FILE.write_text(json.dumps({k: v for k, v in cfg.items() if DEFAULTS.get(k) != v}, indent=2))


def mem_gb() -> float:
    try:
        for ln in open("/proc/meminfo"):
            if ln.startswith("MemTotal:"):
                return int(ln.split()[1]) / (1 << 20)
    except OSError:
        pass
    return 0.0


def model_paths(cfg: dict, role: str) -> tuple[Path, Path]:
    d = Path(cfg["models"]).expanduser()
    (_, model, _), (_, proj, _) = [(u, n, s) for u, n, s in files_for(role, cfg["size"])]
    return d / model, d / proj


# ------------------------------------------------------------------ setup: download the models
def download(url: str, dest: Path, size: int) -> None:
    """Resumable download with a progress line; the file only gets its name once it is complete."""
    if dest.is_file() and dest.stat().st_size == size:
        print(f"  ✓ {dest.name} is already there")
        return
    part = dest.with_suffix(dest.suffix + ".part")
    have = part.stat().st_size if part.exists() else 0
    req = urllib.request.Request(url, headers={"User-Agent": "kladde-setup", **({"Range": f"bytes={have}-"} if have else {})})
    with urllib.request.urlopen(req, timeout=60) as r:
        if have and r.status != 206:
            have = 0
        with open(part, "ab" if have else "wb") as f:
            done, t0 = have, time.time()
            while chunk := r.read(1 << 20):
                f.write(chunk)
                done += len(chunk)
                rate = (done - have) / max(0.1, time.time() - t0) / (1 << 20)
                print(f"\r  {dest.name}: {done / (1 << 30):.2f} / {size / (1 << 30):.2f} GB  ({rate:.1f} MB/s)   ", end="", flush=True)
    print()
    if part.stat().st_size != size:
        raise SystemExit(f"  ✗ {dest.name}: wrong size ({part.stat().st_size} instead of {size}). Run `setup` again, it picks up where it stopped.")
    part.rename(dest)


def cmd_setup(cfg: dict, args) -> None:
    if args.small:
        cfg["size"] = "small"
    elif args.size is None and 0 < mem_gb() < 12 and cfg["size"] == "standard":
        cfg["size"] = "small"
        print(f"{mem_gb():.0f} GB of RAM: using the small models (--size standard forces the large ones).")
    if args.size:
        cfg["size"] = args.size
    d = Path(cfg["models"]).expanduser()
    d.mkdir(parents=True, exist_ok=True)
    roles = ["text"] + (["math"] if cfg["math"] else [])
    total = sum(s for r in roles for _, _, s in files_for(r, cfg["size"]))
    print(f"Downloading the models ({cfg['size']}, {total / (1 << 30):.1f} GB) to {d}")
    for role in roles:
        for url, name, size in files_for(role, cfg["size"]):
            download(url, d / name, size)
    save_config(cfg)
    print("Done.")
    cmd_check(cfg)


def cmd_check(cfg: dict, args=None) -> None:
    ok = True
    binary = find_llama_server(cfg.get("llama_server"))
    print(f"llama-server:  {binary or '✗ not found (install.sh builds it, or install the llama.cpp package)'}")
    ok &= bool(binary)
    for role in ("text", "math"):
        if role == "math" and not cfg["math"]:
            print("Math model:    off (--no-math)")
            continue
        m, p = model_paths(cfg, role)
        there = m.is_file() and p.is_file()
        ok &= there
        print(f"{'Text model:' if role == 'text' else 'Math model:'}    {'✓ ' + m.name if there else '✗ missing: python3 kladde.py setup'}")
    eng = export.engine_name()
    print(f"LaTeX → PDF:   {eng or '– no TeX found (PDF export off; .tex still works)'}")
    print(f"Notebooks:     {Path(cfg['data']).expanduser()}")
    print(f"Memory:        {mem_gb():.1f} GB RAM, models: {cfg['size']}, {'GPU when possible' if cfg['gpu'] else 'CPU only'}")
    if not ok:
        print("\nSomething is still missing, see above.")


# ------------------------------------------------------------------ run
def free_port(preferred: int) -> int:
    with socket.socket() as s:
        try:
            s.bind(("127.0.0.1", preferred))
            return preferred
        except OSError:
            s.bind(("127.0.0.1", 0))
            return s.getsockname()[1]


BROWSERS = ["chromium", "chromium-browser", "google-chrome-stable", "google-chrome", "brave", "brave-browser",
            "microsoft-edge-stable", "vivaldi-stable", "vivaldi"]


def window_profile(base: Path = XDG_DATA) -> Path:
    """The browser profile of the app window, which keeps its size and zoom. The German version called
    it "fenster": that one is renamed, unless a window still has it open (then it is used as it is)."""
    profile, old = base / "window", base / "fenster"
    if old.is_dir() and not profile.exists():
        if os.path.lexists(old / "SingletonLock"):  # Chromium's mark of a profile in use
            return old
        try:
            old.rename(profile)
        except OSError:
            return old
    profile.mkdir(parents=True, exist_ok=True)
    return profile


def open_window(url: str) -> subprocess.Popen | None:
    """An app window without browser chrome (Chromium family), else a normal browser tab.
    KLADDE_BROWSER picks the browser, KLADDE_BROWSER_ARGS adds flags (e.g. --ozone-platform=x11)."""
    for name in [os.environ.get("KLADDE_BROWSER")] + BROWSERS:
        exe = name and shutil.which(name)
        if not exe:
            continue
        profile = window_profile()
        cmd = [exe, f"--app={url}", f"--user-data-dir={profile}", "--class=Kladde", "--name=kladde",
               "--no-first-run", "--no-default-browser-check", "--ozone-platform-hint=auto",
               "--enable-features=TouchpadOverscrollHistoryNavigation", "--disable-features=Translate"]
        cmd += shlex.split(os.environ.get("KLADDE_BROWSER_ARGS", ""))
        return subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    webbrowser.open(url)
    return None


def running_kladde(port: int) -> bool:
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/status", timeout=1) as r:
            return "models" in json.loads(r.read())
    except (OSError, ValueError):
        return False


def cmd_run(cfg: dict, args) -> None:
    if running_kladde(cfg["port"]):  # started a second time: just show the one that runs
        url = f"http://127.0.0.1:{cfg['port']}/"
        print(f"Kladde is already running: {url}")
        if not args.no_window:
            win = open_window(url)
            if win:
                win.wait()
        return
    binary = find_llama_server(cfg.get("llama_server"))
    extra = ([] if cfg["gpu"] else ["-ngl", "0"]) + [str(a) for a in cfg.get("llama_args") or []]
    logs = XDG_DATA / "logs"
    models: dict = {}
    for role in ("text", "math"):
        if role == "math" and not cfg["math"]:
            models[role] = None
            continue
        m, p = model_paths(cfg, role)
        models[role] = Model(role, m, p, cfg[f"{role}_port"], binary, logs / f"{role}.log", extra)
    for m in models.values():
        if m:
            m.start()
    store = Store(Path(cfg["data"]).expanduser())
    app = App(store, Recognizer(models["text"], models["math"]), models, VERSION)
    port = free_port(cfg["port"])
    httpd = serve(app, port)
    url = f"http://127.0.0.1:{port}/"
    print(f"Kladde is running: {url}   (notebooks in {store.root})")
    for role, m in models.items():
        if m and m.state in ("missing", "error"):
            print(f"  {role}: {m.detail}")

    stop = threading.Event()

    def shutdown(*_):
        stop.set()

    signal.signal(signal.SIGINT, shutdown)
    signal.signal(signal.SIGTERM, shutdown)
    win = None if args.no_window else open_window(url)
    try:
        while not stop.is_set():
            if win is not None and win.poll() is not None:  # the app window was closed
                break
            stop.wait(0.5)
    finally:
        print("Stopping Kladde …")
        httpd.shutdown()
        for m in models.values():
            if m:
                m.stop()


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(prog="kladde", description="Handwriting → LaTeX, locally.")
    ap.add_argument("command", nargs="?", default="run", choices=["run", "setup", "check"])
    ap.add_argument("--port", type=int)
    ap.add_argument("--no-window", action="store_true", help="open no window, only start the server")
    ap.add_argument("--data", help="folder for the notebooks (default ~/Kladde)")
    ap.add_argument("--models", help="folder for the models")
    ap.add_argument("--llama-server", help="path to llama-server")
    ap.add_argument("--size", type=size_name, choices=list(MODEL_SETS), help="standard (~5 GB) or small (~3 GB)")
    ap.add_argument("--small", action="store_true", help="short for --size small")
    ap.add_argument("--klein", action="store_true", dest="small", help=argparse.SUPPRESS)  # the German version's name
    ap.add_argument("--no-math", action="store_true", help="without the math model (saves ~2.5 GB of RAM)")
    ap.add_argument("--cpu", action="store_true", help="run the models on the CPU only (no GPU)")
    ap.add_argument("--text-port", type=int)
    ap.add_argument("--math-port", type=int)
    return ap


def main() -> None:
    args = parser().parse_args()
    cfg = load_config()
    for k in ("port", "data", "models", "llama_server", "size", "text_port", "math_port"):
        v = getattr(args, k)
        if v is not None:
            cfg[k] = v
    if args.small:
        cfg["size"] = "small"
    if args.no_math:
        cfg["math"] = False
    if args.cpu:
        cfg["gpu"] = False
    {"run": cmd_run, "setup": cmd_setup, "check": cmd_check}[args.command](cfg, args)


if __name__ == "__main__":
    main()
