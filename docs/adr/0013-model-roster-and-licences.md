# ADR-0013: Model roster and licences

**Status:** Proposed (decided after SP-MODELS, which is paused until after 0.4; until then Qwen3-VL-2B reads as in 0.3, the fallback)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Only open-source models and no cloud. Weights trained on non-commercial data must never be bundled. A third to a half of real formulas will need a correction anyway, so the reader has to be good enough and say where it is unsure.

## Decision

| Model | Role | Size | Licence | Delivery |
| --- | --- | --- | --- | --- |
| Qwen3.5-2B | reader | Q8_0 2.01 GB or Q4_K_M 1.28 GB, plus 0.67 GB | Apache-2.0 | default if SP-MODELS passes |
| Qwen3-VL-2B-Instruct | reader from 0.3 | 1.83 + 0.82 GB | Apache-2.0 | fallback |
| Qwen3.5-0.8B | small reader | 0.53 + 0.21 GB | Apache-2.0 | 8 GB laptops; phones as an opt-in after SP-PHONE-AI |
| Uni-MuMER-Qwen3-VL-2B | formulas | 1.83 + 0.82 GB | the model card says Apache-2.0, but it was trained with MathWriting (CC BY-NC-SA 4.0) | opt-in download behind a licence notice, only with a gain of ≥ 5 points; never bundled; the home server caches it only after the admin agrees |

- Excluded: HunyuanOCR (its licence excludes the EU), LFM3-VL and DeTikZify.
- Downloads are resumable and pinned by SHA-256 and Hugging Face revision in `models/manifest.toml`.
- Crops: text with an x-height of 32 to 40 px, formulas with 64 to 256 image tokens, labels with 64, never 1,024. Reading uses `n_probs: 5`, no thinking mode, streamed.

## The reader of Test 3: Qwen3-VL-2B Q4_K_M (20 December 2026)

Test 3 reads on the laptop R1, and the owner's rule (plan, "20.12.2026, Lesemodell in Test 3") makes the small pair the default if it reads at most 0.5 points worse in CER and at most 1 point worse in formula exact match than Q8_0. Both were run with the SP-MODELS harness on the same 270 synthetic crops (Hershey handwriting, not the owner's), with the prompts of 0.3, `--image-max-tokens 1024`, temperature 0 and 2 threads:

| | Q8_0 + mmproj F16 (0.3) | Q4_K_M + mmproj Q8_0 | Difference |
| --- | --- | --- | --- |
| Download | 2.65 GB | 1.55 GB | |
| Text lines, CER (150 lines, 5,950 characters) | 0.47 % | 0.57 % | +0.10 points |
| Text lines read exactly | 137 of 150 | 134 of 150 | |
| Formulas, exact match after KaTeX normalisation (80) | 48.8 % (39) | 50.0 % (40) | +1.2 points |
| Formulas KaTeX accepts | 100 % | 100 % | |
| Code lines, CER without white space (20 lines, 463 characters) | 0.43 % | 0.65 % | +0.22 points |
| Labels read exactly (20) | 11 | 9 | −2 labels |
| Wrong readings that have a token below 75 % | 49 of 64 | 51 of 69 | |
| Right readings that have one (false alarms) | 31 of 206 | 33 of 201 | |
| Peak memory of llama-server | 5.6 GB | 3.6 GB | |

- **Q4_K_M with the Q8_0 projector is the default reader** (`tier = "default"` in `models/manifest.toml`); Q8_0 with the F16 projector stays in the manifest as the fallback. Both pass the rule's two numbers.
- Labels and code are not part of the rule and are small samples (20 each). They go the other way, by two labels and one line of code, and are the first thing to look at on the owner's handwriting.
- The uncertainty mark at 75 % catches about three quarters of the wrong readings at 16 % false alarms for both, below the spike's target of 90 %. The threshold is calibrated on the golden set, as planned.
- Timings are not in the table: the Q4 run shared the build machine with other work. On that machine (4 cores, 2 threads for the model) a text line took about 11 s with Q8_0. Test 3 measures the speed on R1 and does not gate on it (plan, "20.12.2026, Abnahme der Erkennung in Test 3").
- The raw records stay on the build machine beside the spike (`sp-models/runs/v0-synthetic-t2` and `v0-synthetic-t2-q4-20261220`); 24 of the Q4 replies with their crops are the replay fixtures in `crates/recognize/tests/fixtures/`.
- All hashes in the manifest are filled in from the Hugging Face tree at the pinned revisions; Qwen3.5-2B is listed as `candidate` until SP-MODELS has run on the owner's handwriting.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-MODELS (10 days, needs the owner's handwriting) | The smallest Apache- or MIT-licensed model with CER at most 0.5 points above 0.3, formula exact match at most 1 point below 0.3, and p50 ≤ 2 s on R7; uncertainty marks ≥ 90 % of the errors at ≤ 20 % false alarms | Qwen3-VL-2B stays; uncertainty from two readings |

## Consequences

- This ADR also sets the local recognition budget for R1 (budget row 10, target p50 ≤ 3 s).
- A model or prompt change merges only if the golden gates hold: CER +0.5 points at most, formula exact match −1 point at most, diagram F1 −1 point at most, p95 latency +10 % at most.
- The licence gate (`cargo xtask licenses`, M1) also checks the model manifest.

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Erkennung, Satz und Export; Meilensteine (SP-MODELS, Golden Set v0)](../plan.md)
- [Architecture §8](../design/architecture.md)
- [Research: recognition](../design/research/recognition.md)
- [Spike registry](../spikes.md)
