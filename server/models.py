"""The two recognition models, each served by its own llama-server (llama.cpp, MIT).

text: Qwen3-VL-2B-Instruct (Apache-2.0) reads lines of German or English notes with math in between.
math: Uni-MuMER-Qwen3-VL-2B (Apache-2.0), trained on handwritten formulas, re-reads lines that are
      only a formula.

Kladde starts the servers itself and stops them when it exits. If one is already running on its
port with the right model (started by hand, say), it is used as it is.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import threading
import time
import urllib.error
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path

HF = "https://huggingface.co"
# Which files make up each size; "standard" reads best, "small" needs about half the memory.
MODEL_SETS = {
    "standard": {
        "text": ("Qwen/Qwen3-VL-2B-Instruct-GGUF", "Qwen3VL-2B-Instruct-Q8_0.gguf", 1834427424,
                 "mmproj-Qwen3VL-2B-Instruct-F16.gguf", 819394848),
        "math": ("mradermacher/Uni-MuMER-Qwen3-VL-2B-GGUF", "Uni-MuMER-Qwen3-VL-2B.Q8_0.gguf", 1834428608,
                 "Uni-MuMER-Qwen3-VL-2B.mmproj-f16.gguf", 819395616),
    },
    "small": {
        "text": ("Qwen/Qwen3-VL-2B-Instruct-GGUF", "Qwen3VL-2B-Instruct-Q4_K_M.gguf", 1107409952,
                 "mmproj-Qwen3VL-2B-Instruct-Q8_0.gguf", 445053216),
        "math": ("mradermacher/Uni-MuMER-Qwen3-VL-2B-GGUF", "Uni-MuMER-Qwen3-VL-2B.Q4_K_M.gguf", 1107411136,
                 "Uni-MuMER-Qwen3-VL-2B.mmproj-Q8_0.gguf", 445053984),
    },
}
# Earlier names of the sets (Kladde started out in German): still accepted on the command line and in the config.
SIZE_ALIASES = {"klein": "small"}
# llama-server flags per model. Uni-MuMER saw 65,536 to 262,144 px images in training (64 to 256 tokens).
# --poll 0: idle threads sleep instead of spinning, so the two servers do not slow each other down.
FLAGS = {
    "text": ["-c", "4096", "--image-max-tokens", "1024", "--poll", "0"],
    "math": ["-c", "2048", "--image-min-tokens", "64", "--image-max-tokens", "256", "--poll", "0"],
}


def files_for(role: str, size: str) -> list[tuple[str, str, int]]:
    """[(url, filename, bytes)] for one model of a set."""
    repo, model, msize, proj, psize = MODEL_SETS[size][role]
    return [(f"{HF}/{repo}/resolve/main/{model}", model, msize), (f"{HF}/{repo}/resolve/main/{proj}", proj, psize)]


def find_llama_server(hint: str | None = None) -> str | None:
    for c in (hint, os.environ.get("KLADDE_LLAMA_SERVER")):
        if c and Path(c).is_file() and os.access(c, os.X_OK):
            return str(Path(c).resolve())
    for name in ("llama-server", "llama.cpp-server"):
        p = shutil.which(name)
        if p:
            return p
    data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
    for d in (data / "kladde/llama.cpp/build/bin", Path("/usr/local/bin"), Path("/opt/llama.cpp/bin")):
        if (d / "llama-server").is_file():
            return str(d / "llama-server")
    return None


class ModelError(RuntimeError):
    pass


@dataclass
class Model:
    role: str  # "text" or "math"
    model_path: Path
    mmproj_path: Path
    port: int
    binary: str | None
    log_path: Path
    extra: list[str] = field(default_factory=list)
    state: str = "stopped"  # missing | stopped | starting | ready | error
    detail: str = ""
    proc: subprocess.Popen | None = None
    lock: threading.Lock = field(default_factory=threading.Lock)

    @property
    def url(self) -> str:
        return f"http://127.0.0.1:{self.port}"

    def _get(self, path: str, timeout: float = 2.0):
        with urllib.request.urlopen(self.url + path, timeout=timeout) as r:
            return json.load(r)

    def _serving_us(self) -> bool | None:
        """True: our model answers on the port. False: something else does. None: nothing there."""
        try:
            data = self._get("/v1/models")
        except urllib.error.HTTPError as e:
            return True if e.code == 503 else False  # 503: still loading
        except (OSError, ValueError):
            return None
        ids = " ".join(str(m.get("id", "")) + " " + str(m.get("model", "")) for m in data.get("data", data.get("models", [])))
        return self.model_path.name in ids or self.model_path.stem in ids

    def start(self) -> None:
        """Start (in the background) unless it is up already. Safe to call again."""
        with self.lock:
            if self.state in ("starting", "ready"):
                return
            if not (self.model_path.is_file() and self.mmproj_path.is_file()):
                self.state, self.detail = "missing", "model files missing: python3 kladde.py setup"
                return
            here = self._serving_us()
            if here is False:
                self.state, self.detail = "error", f"port {self.port} is taken by another program"
                return
            if here is None:
                if not self.binary:
                    self.state, self.detail = "error", "llama-server not found (see README)"
                    return
                self.log_path.parent.mkdir(parents=True, exist_ok=True)
                cmd = [self.binary, "-m", str(self.model_path), "--mmproj", str(self.mmproj_path),
                       "--host", "127.0.0.1", "--port", str(self.port), "-np", "1", "--no-webui",
                       *FLAGS[self.role], *self.extra]
                log = open(self.log_path, "ab")
                self.proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                             start_new_session=True)
            self.state, self.detail = "starting", ""
        threading.Thread(target=self._wait_ready, daemon=True).start()

    def _wait_ready(self) -> None:
        t0 = time.time()
        while time.time() - t0 < 600:
            if self.proc and self.proc.poll() is not None:
                self.state = "error"
                self.detail = f"llama-server exited (code {self.proc.returncode}), see {self.log_path}"
                return
            try:
                if self._get("/health").get("status") == "ok":
                    self.state, self.detail = "ready", ""
                    return
            except (OSError, ValueError):
                pass
            time.sleep(0.5)
        self.state, self.detail = "error", "llama-server did not start"

    def stop(self) -> None:
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        self.proc = None
        self.state = "stopped"

    def wait_ready(self, timeout: float = 600) -> bool:
        t0 = time.time()
        while self.state == "starting" and time.time() - t0 < timeout:
            time.sleep(0.2)
        return self.state == "ready"

    def chat(self, image_png_b64: str, prompt: str, system: str | None = None, max_tokens: int = 256,
             timeout: float = 180) -> tuple[str, dict]:
        """One image and a prompt -> the model's reply and llama-server's timings. Image first, as in
        Uni-MuMER's training."""
        if self.state != "ready" and not self.wait_ready(timeout):
            raise ModelError(f"{self.role} model not ready: {self.detail or self.state}")
        msgs = [{"role": "system", "content": system}] if system else []
        msgs.append({"role": "user", "content": [
            {"type": "image_url", "image_url": {"url": "data:image/png;base64," + image_png_b64}},
            {"type": "text", "text": prompt},
        ]})
        body = {"messages": msgs, "temperature": 0, "max_tokens": max_tokens, "stream": False, "cache_prompt": True}
        req = urllib.request.Request(self.url + "/v1/chat/completions", json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                data = json.load(r)
        except urllib.error.HTTPError as e:
            raise ModelError(f"{self.role}: HTTP {e.code} {e.read()[:300]!r}") from e
        except OSError as e:
            raise ModelError(f"{self.role}: {e}") from e
        text = data["choices"][0]["message"].get("content") or ""
        t = data.get("timings") or {}
        return text, {"prompt_n": t.get("prompt_n"), "predicted_n": t.get("predicted_n"),
                      "ms": round((t.get("prompt_ms") or 0) + (t.get("predicted_ms") or 0))}

    def status(self) -> dict:
        if self.state == "error" and self.proc is None and self._serving_us():
            self.state = "ready"
        return {"state": self.state, "detail": self.detail, "model": self.model_path.name, "port": self.port}
