# ADR-0012: Recognition runtime

**Status:** Proposed (decided after SP-LLAMA-ANDROID, SP-PHONE-AI)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Recognition must not slow down the pen, must survive model crashes, and has to run on the server, on desktops and perhaps on phones. 0.3 sent base64 PNGs to llama-server.

## Decision

- llama.cpp `llama-server` (commit `e73bdeb`, MIT) as a child process over a unix socket, started with `--poll 0 --prio -1` and nice 10. On the server it runs in its own container (compose profile `ai`, without network access to the outside).
- **One scheduler per machine:** visible pages first, ageing, round robin across people; 1 job on a CPU, 2 to 4 on a GPU; no start while the pen is down and for 300 ms after; 2 retries, then "Nicht lesbar".
- A reading job starts after 1.5 s of rest or when a new line begins. Its key is the region hash plus the model; changed strokes cancel it. Leases (`Claim` with 60 s) prevent double work.
- During a pen session devices use max(1, cores / 2) threads, otherwise all of them.
- Phones read through the home server. A local 0.8B model is an opt-in, and only if SP-PHONE-AI passes. On Android, llama-server starts from `nativeLibraryDir`.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-LLAMA-ANDROID (2 days) | llama-server starts from `nativeLibraryDir`; the APK grows by ≤ 12 MB | `llama-cpp-2` in an `:ai` process; otherwise a companion APK "Paigares KI" |
| SP-PHONE-AI (3 days) | Qwen3.5-0.8B Q4: p95 ≤ 6 s per line, ≤ 5 % battery per lecture, no low-memory kill | Phones read through the server |

## Consequences

- A model crash cannot take the notebook down.
- Budget rows 10 and 19 measure the cost on the server and on R1.
- The `Recognizer` trait keeps an in-process backend possible.

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Erkennung, Satz und Export; Geräte und Rollen](../plan.md)
- [Architecture §8, §16 (S7, S10)](../design/architecture.md)
- [Research: recognition](../design/research/recognition.md)
- [Research: quality](../design/research/quality.md)
- [Spike registry](../spikes.md)
