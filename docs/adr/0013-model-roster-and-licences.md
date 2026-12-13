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
