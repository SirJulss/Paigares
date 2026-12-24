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

## As built in Test 3 (20 December 2026)

`paigares-recognize` runs the reader on desktops; the spikes above concern phones only and stay open.

- **Transport:** a unix socket `llama.sock` in a run directory with mode 0700. Where there are no unix sockets (Windows) or the path is longer than 100 bytes, loopback TCP on a port the system picked, with a 192-bit random API key passed in `LLAMA_API_KEY`, never as an argument.
- **Flags** come from `models/manifest.toml`: `-np 1 -c 4096 --no-webui --poll 0 --prio -1 --reasoning off --cache-ram 0 --offline --no-slots`, then the model's own (`--image-max-tokens 1024` for Qwen3-VL-2B). The supervisor adds model, projector, address and `-t`. nice 10 comes from running the server through `nice -n 10`; Windows uses the priority class below normal.
- **Threads** are a start flag of llama-server. A pen session starts with the first pen contact and ends after 2 minutes without the pen. When the wanted count (max(1, cores / 2) in a session, all cores otherwise) differs from the running server's, the server is restarted before the next crop, never during one. A restart costs one model load (about 2 s for Qwen3-VL-2B from the page cache).
- **Lifecycle:** the server starts with the first crop and is killed when the reader is dropped. A server left behind by a killed app is found through a pid file and stopped before the next start (Linux, where the command line of the process can be checked). A crash is noticed when the next crop asks for the server; five failures within 60 s open a circuit breaker for 60 s. A server that is alive but lets a crop run into the longest timeout is killed and started again.
- **Requests:** `POST /v1/chat/completions`, streamed, `n_probs: 5`, temperature 0, no thinking, the kind's token cap. Cancel and timeout close the socket. A timeout doubles the timeout of the following crops (at most 8 times the table's value), so a slow machine reads slowly instead of reporting "Nicht lesbar".
- **Scheduler:** one worker; priority with ageing, then age; no start while the pen is down and for 300 ms after; 2 retries after 0.5 s and 2 s (other jobs run in between), then unreadable; unusable output ("NONE") is not retried. While the model files are missing or the breaker is open, jobs stay queued and the queue rests 5 s between tries; nothing becomes unreadable for that. Waiting lifts background work to just below the visible page, never onto it. Round robin across people and GPU slots wait for the home server's reader.
- **Confidence:** a token at which the text goes on as it was read with less than 80 % makes a reading unsure ([ADR-0013](0013-model-roster-and-licences.md), "What counts as unsure"; until 24 December 2026 the bare token probability, at 75 %). Up to 3 alternatives replace one unsure token by a runner-up with at least 5 %.
- **Downloads** run through the system's `curl` ([ADR-0047](0047-recognizer-dependencies.md)); `paigares models fetch --data <DIR>` and, since 23 December 2026, `reader.download` in the desktop app start one.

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
