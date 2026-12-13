# Lab

The nightly lab runs on R7, the home server, and does what hosted CI cannot: long property and fuzz runs, the handwriting golden set on real models, Android emulators, the real app in Linux VMs, soak tests and the full screenshot matrix (plan, "Tests und CI"). It has 4 hours a night.

It is not a GitHub Actions runner. A systemd timer pulls `main` and runs `lab/nightly.sh`, which exports that commit into a throwaway directory and runs each suite in a throwaway rootless podman container with CPU and memory limits. The containers see only the snapshot and their build caches, never the production data volume. Pull requests never run code here; GitHub advises against self-hosted runners for public repositories for exactly that reason.

## Suites

| Suite | What it measures | State |
| --- | --- | --- |
| `test` | All Rust tests with 100,000 property-test cases, the JavaScript build and Vitest | runs |
| `audit` | Behave audit counts per check | runs |
| `image` | Builds `deploy/Dockerfile`, checks health over the unix socket, records the image size (budget row 14: 120 MB) | runs |
| `golden` | Handwriting golden set on the models: CER, formula exact match, latency p50 and p95 (budget row 10) | M0, after SP-MODELS |
| `fuzz` | Fuzz rotation, 20 minutes per target | M0 |
| `mutants` | cargo-mutants on the changed files of `model`, `core`, `sync` | M1 |
| `android` | Emulator API 29 and the latest: start time, FrameTimeline, memory, renderer crash, camera round trip | M1 |
| `desktop` | The real app under tauri-driver in Fedora and Arch VMs | M1 |
| `netem`, `soak` | Three-device sync under `tc netem`; 90-minute soak | M2 |
| `screens`, `tex` | Full beauty matrix; pdfLaTeX and LuaLaTeX goldens | M1, M3 |

Each suite appends JSON lines to `~/paigares-lab/metrics/<year>-<month>.jsonl`:

```json
{"ts":"2026-12-15T02:14:09Z","commit":"<sha>","suite":"image","metric":"size_mb","value":96.4,"unit":"MB"}
```

Every suite also records `duration_s` and `ok`. The dashboard (planned with the `dataviz` skill) reads these files. When a suite fails and reporting is on, the lab opens an issue "Lab: <suite> fails on main", or comments on the open one.

## Setup on R7 (owner step 10)

1. A user `paigares-lab` with rootless podman, and KVM for the emulators: `sudo usermod -aG kvm paigares-lab`, then `sudo loginctl enable-linger paigares-lab`.
2. As that user, build the image and install the script and the units:

   ```sh
   git clone https://github.com/SirJulss/paigares.git ~/src/paigares && cd ~/src/paigares
   podman build -t paigares-lab -f lab/Containerfile lab/
   install -D -m 0755 lab/nightly.sh ~/.local/bin/paigares-lab-nightly
   install -D -m 0644 lab/systemd/paigares-lab-nightly.service lab/systemd/paigares-lab-nightly.timer \
     -t ~/.config/systemd/user/
   systemctl --user daemon-reload && systemctl --user enable --now paigares-lab-nightly.timer
   ```

   Copy `lab/nightly.sh` again when it changes on `main`.
3. Settings in `~/.config/paigares-lab/env`, for example `LAB_CPUSET=2-5` to pin the cores the measurements use. `lab/nightly.sh` lists every setting.
4. For issues: a fine-grained token for this repository with Issues: write and Metadata: read, saved in `~/.config/paigares-lab/token` with mode 600, and `LAB_REPORT=1` in the env file. It exists only on R7.
5. For the golden set (M0): a read-only deploy key for the private repository `SirJulss/paigares-golden`.

Try it by hand: `~/.local/bin/paigares-lab-nightly audit`, and read the log in `~/paigares-lab/logs/`.
