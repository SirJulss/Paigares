# Local recognition for the Paigares rebuild: state of the art, December 2026

**How this was researched.** I used Hugging Face model cards and GitHub READMEs fetched in this session, the local llama.cpp checkout at `/home/user/tools/llama.cpp` (December 2026), and the current code at `/home/user/kladde`. I also ran one CPU measurement on this machine.

Some limits apply:
- The shared web-search budget ran out after four queries.
- arxiv.org and developers.googleblog.com are blocked from this session, so they would have to be allowed in the network settings to check paper-only numbers.
- Claims I could not check are marked *(unverified)*.

## Findings

### 1. Handwritten text and formulas to LaTeX

**Today's stack** (`/home/user/kladde/crates/paigares-server/src/models.rs`, `recognize.rs`):
- Qwen3-VL-2B Q8_0 (1.83 GB, plus 0.82 GB vision projector) reads every piece, with up to 1024 image tokens per crop.
- Uni-MuMER re-reads a piece when its reading is only a formula. So formula lines are read twice.
- Together that is about 5.3 GB of model files.

**Measured on this machine.** The setup was 4 vCPU Xeon at 2.3 GHz (AVX-512/AMX), a CPU-only llama.cpp build, Qwen3-VL-2B Q8_0 and an F16 projector:
- Encoding an image at 256 visual tokens took **1.9 s**. At 1024 tokens it took **14.3 s**, so 4× the tokens cost 7.4× the time.
- Generating text ran at about **21 tokens/s**. A 30-token line costs about 1.5 s of generation on top of encoding.
- Crop size and output length dominate the time. A weak laptop is probably 1.5–2× slower *(unmeasured)*.

**Candidate models.** All of these load in the local llama.cpp converter.

| Model | Size / GGUF | Licence | Evidence | Fit |
|---|---|---|---|---|
| **Qwen3.5-2B** ([card](https://huggingface.co/Qwen/Qwen3.5-2B)) | Q8_0 2.01 GB, Q4_K_M 1.28 GB + projector 0.67 GB ([files](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF)) | Apache-2.0 | Versus Qwen3-VL-2B: OCRBench 85.4 vs 79.2, CC-OCR 75.8 vs 68.3, OmniDocBench1.5 80.9 vs 65.9 (non-thinking mode) | Best general reader for its size |
| **Qwen3.5-0.8B** | Q8_0 0.81 GB, Q4_K_M 0.53 GB + 0.21 GB ([files](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF)) | Apache-2.0 | OCRBench 79.1, the same as today's 2B | Phones, weak laptops |
| **Uni-MuMER-Qwen3-VL-2B** ([card](https://huggingface.co/phxember/Uni-MuMER-Qwen3-VL-2B)) | Q8_0 1.83 + 0.82 GB; Q4_K_M 1.11 + 0.45 GB | Apache-2.0 | Exact-match rate: CROHME14 83.27 %, CROHME23 70.96 %, HME100K 69.31 %, **MathWriting 50.66 %** | Formula specialist |
| MiniCPM-V 4.6 ([card](https://huggingface.co/openbmb/MiniCPM-V-4_6)) | about 1B (Qwen3.5-0.8B + SigLIP2-400M); Q4_K_M 0.53 GB + 1.11 GB projector ([files](https://huggingface.co/openbmb/MiniCPM-V-4.6-gguf)) | Apache-2.0 | Claims Qwen3.5-2B-level OCRBench; runs on Android in demos | Phone alternative |
| MiniCPM-OCR-1.0 ([card](https://huggingface.co/openbmb/MiniCPM-OCR-1.0)) | 1.3B, GGUF available | Apache-2.0 | olmOCR-Bench 82.7; handwriting and LaTeX examples; Chinese/English focus | Test on our own set |
| PaddleOCR-VL-1.5 ([card](https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.5)) / GLM-OCR ([card](https://huggingface.co/zai-org/GLM-OCR)) | 0.9B each | Apache-2.0 / MIT | OmniDocBench v1.5 94.5 / 94.62; no claims for handwriting or German | Scanned slides |
| Gemma 4 E2B ([card](https://huggingface.co/google/gemma-4-E2B-it)) | 2.3B effective, 5.1B total, about 150M vision encoder | Apache-2.0 | Lists handwriting recognition; image budgets of 70–1120 tokens | Android route via LiteRT-LM |
| DeepSeek-OCR-2, LightOnOCR-2-1B, dots.ocr, InternVL3.5-2B | 3B / 1B / 1.7B language model / 2.3B | Apache / Apache / MIT / Apache | Benchmarks on printed documents only | Not a first choice |
| HunyuanOCR | 1B | Licence "DOES NOT APPLY IN THE EUROPEAN UNION, UNITED KINGDOM AND SOUTH KOREA" ([LICENSE](https://huggingface.co/tencent/HunyuanOCR/raw/main/LICENSE)) | – | **Excluded** (user is in Germany) |
| LFM3-VL-2B ([card](https://huggingface.co/LiquidAI/LFM3-VL-2B)) | 1.92B | LFM Open License v1.0 | OCRBench v1 86.3 | **Excluded**: licence is not permissive |

**Observations:**
- **Thinking mode.** The Qwen3.5-2B card warns that this model is more prone to thinking loops. Use non-thinking mode.
- **Faster generation.** The local converter exports Qwen3.5's multi-token-prediction heads, and llama.cpp offers `--spec-type draft-mtp` (`/home/user/tools/llama.cpp/docs/speculative.md`). The speed-up is unmeasured.
- **Real formulas are hard.** Uni-MuMER drops from 83 % on CROHME14 to 51 % on MathWriting, Google's diverse set of real pen input. Expect a third to a half of real lecture formulas to need a correction. A confidence display and fast correction are core features, not polish.
- **OCR specialists don't prove handwriting.** None of the document-OCR models publishes a handwriting benchmark. llama.cpp warns that they need their exact training prompts (`docs/multimodal.md`).
- **Small dedicated models:**
  - [TexTeller 3](https://github.com/OleehyO/TexTeller): Apache-2.0, about 0.3B, trained on 80M formula pairs, ONNX. Its README still lists handwriting support as an open item.
  - [TrOCR German](https://huggingface.co/fhswf/TrOCR_german_handwritten): AFL-3.0, 0.6B, CER 4.1 %, text only.
  - Older formula models (CoMER, PosFormer) reach about 60 % on CROHME14 *(unverified)*.
  - All are baselines, not main readers.
- **No good open model reads pen strokes directly.**
  - [OnlineHTR](https://github.com/PellelNitram/OnlineHTR) (MIT) is English only and publishes no accuracy.
  - [InkSight](https://huggingface.co/Derendering/InkSight-Small-p) (Apache-2.0) goes the other way, from image to ink.
  - MyScript, Google ML Kit Digital Ink and Windows Ink Analysis are proprietary *(not re-verified)*.
  - Strokes are still the best input for splitting the page into lines and words, word order and recognising shapes.

### 2. Diagrams

**Datasets:**
- [DIDI](https://github.com/google-research/google-research/blob/master/didi_dataset/README.md) (CC BY 4.0): ink stored as NDJSON, together with the Graphviz DOT prompts the drawers copied. So the ground truth is a graph.
- FC_A (CC BY-NC-SA), FC_B and FA (finite automata; no licence stated) and hdBPMN (CC BY 4.0), all in COCO format ([collection](https://github.com/bernhardschaefer/handwritten-diagram-datasets)).
- I could not identify "FCDB" or "DrawnUI", and found no open hand-drawn UML dataset (search exhausted).

**Approaches:**
- **Detector networks** (Arrow R-CNN, DiagramNet) are trained on a few hundred diagrams per domain. I found no ready-to-use checkpoints *(unverified)*.
- **Sketch straight to TikZ:** [DeTikZify v2.5](https://github.com/potamides/DeTikZify) has 8B parameters, refines its output with a search procedure (MCTS), needs TeX Live, and doesn't state a weight licence. It is too slow and too free-form for live notes.
- **Asking the VLM for coordinates is a trap.** llama.cpp itself logs "Qwen-VL models require at minimum 1024 image tokens to function correctly on grounding tasks". Here that means about 14 s of encoding before any coordinate is generated.
- **Structured output is cheap.** llama-server accepts a JSON schema, a GBNF grammar or `response_format` per request (`tools/server/README.md`). With llguidance built in, computing the allowed tokens costs about 50 µs per step (`docs/llguidance.md`).

### 3. Runtimes per platform

- **llama.cpp** is the only runtime that runs every candidate model on every target:
  - Backends: CPU (including Arm KleidiAI), Vulkan, Metal, CUDA, and Hexagon NPU (HTP v73–v81).
  - OpenCL on Adreno GPUs: verified on Adreno 750/830/840 and X Elite; older A6x phone GPUs are unsupported (`docs/backend/OPENCL.md`).
  - The Rust crate [llama-cpp-2](https://github.com/utilityai/llama-cpp-rs) (MIT/Apache) contains `mtmd.rs` (vision) and `llguidance_sampler.rs`, so recognition can run inside the Tauri core.
  - Android needs this in-process route: apps targeting API 29+ may not run executables from writable storage *(not re-verified)*.
- **[LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM)** (Apache-2.0):
  - Runs on Android, iOS, desktop and web, using GPU and NPU.
  - Kotlin, C++ and Python bindings are stable; the Rust binding's status is unclear.
  - Supports Gemma 3n/4 with vision, but uses its own model format, not GGUF.
- **MLC-LLM, ONNX Runtime Mobile, ExecuTorch:** I could not verify their support for current small vision models. ONNX Runtime suits tiny classifiers.

### 4. Code

- **Reading:** the VLM with the existing code prompt.
- **Indentation:** should come from where each line starts on the page, not from the model.
- **Language detection:**
  - [Magika](https://github.com/google/magika) (Apache-2.0): a few MB, about 5 ms per file, has a Rust crate. Its README admits that short snippets are a weakness.
  - [hyperpolyglot](https://github.com/monkslc/hyperpolyglot) (MIT/Apache) needs file paths.

## Recommendations for the rebuild (in priority order)

**P0: foundations**
1. **Recognition is a service with a fixed contract.** A job is (region, hash of its strokes, kind, language, model and prompt version). A result is (text/LaTeX, confidence, timings).
   - Results sync as data, so any device or the server can be the worker. This covers both modes: the server reads everything, or each device reads and the server only syncs.
   - Ink stays the source of truth.
2. **One runtime: llama.cpp with GGUF everywhere.**
   - Desktop: a bundled llama-server sidecar.
   - Android: in-process via llama-cpp-2.
   - Build with llguidance and pin a commit.
3. **A model manifest:** id, files, SHA-256, sizes, licence, device tier, prompts and token budgets. Devices download models from Hugging Face or from a mirror on the home server over the tailnet.
4. **An evaluation harness and a golden test set before any model swap** (details below).

**P1: recognition speed and quality**

5. **Switch models only after an A/B test on our own set.** Use Qwen3.5-2B (non-thinking) on desktop and server and Qwen3.5-0.8B on weak devices. Keep Uni-MuMER as the formula specialist.
6. **Decide "is this a formula?" from the strokes** (fraction bars, raised and lowered parts, symbol density). Send formulas straight to the math model instead of reading them twice.
   - Use the average token probability as confidence.
   - Low confidence triggers a second reading and a subtle underline in the preview.
7. **Crop policy:**
   - Scale so the handwriting's lowercase letters are about 32–40 px tall.
   - Use 64–256 image tokens per crop; never 1024 for handwriting.
   - Wait 1.5–3 s after the pen lifts before reading.
   - Read the visible region first and cancel jobs whose strokes have changed.
   - Plain text lines get plain output, no JSON.

**P1: diagrams**

8. **Build a shared geometry kernel in Rust** (also compiled to WASM for the web UI). It recognises lines, arrows, circles and ellipses, rectangles, diamonds, dashed lines and arrowheads, then assembles the graph.
   - The VLM reads only the labels, from 64-token crops.
   - A JSON-schema reading of the whole diagram serves only as a second opinion.
   - Every diagram is stored as graph JSON. The themed SVG preview and the TikZ export are both rendered from it.

| Type | What the strokes show | LaTeX output |
|---|---|---|
| Automaton | Circles, double circle, arrow from outside | TikZ `automata` (exists today) |
| Flowchart | Rectangles, diamonds, rounded boxes, parallelograms; "yes/no" or "ja/nein" near diamonds | TikZ `shapes.geometric`, positions snapped to a grid |
| UML class | Rectangle with 1–2 horizontal dividers; hollow triangle, diamond or dashed arrows | TikZ `rectangle split` |
| Tree / graph | Nodes; edges with or without arrows; weights on edges | `forest` / TikZ at the sketched positions |
| Function plot | Two crossing axes with arrowheads, tick marks, a curve | pgfplots; an exact `\addplot` when a written formula fits the curve |

**P2: code and platforms**

9. **Code regions:**
   - Indentation by clustering where lines start.
   - The language comes from the notebook default, an allowed-values field in the VLM output, and keyword voting. Magika only breaks ties.
   - Fix typos against a keyword list per language.
   - Typeset with `listings` or `algpseudocode`.
10. **Model per device:**

| Device | Reader | Formulas | Files | Backend |
|---|---|---|---|---|
| Home server / strong desktop | Qwen3.5-2B Q8_0 | Uni-MuMER Q8_0 | ≈5.3 GB | CUDA / Vulkan / Metal; 2–4 parallel slots for continuous batching |
| 16 GB laptop, CPU only | Qwen3.5-2B Q4_K_M | Uni-MuMER Q4_K_M, loaded on demand | ≈3.5 GB | CPU / Vulkan |
| 8 GB laptop | Qwen3.5-0.8B Q8_0 | same model | ≈1.0 GB | CPU / Vulkan |
| Android | The server reads by default; opt-in Qwen3.5-0.8B Q4_K_M, run while idle or charging | server | ≈0.74 GB | CPU; OpenCL on Adreno 7xx/8xx |

11. **Without any model the app stays usable:**
    - Headings, lists, tables and diagram structure come from geometry alone.
    - Regions not yet read are exported as embedded vector ink.
    - A status chip appears only when the queue is not empty ("12 regions waiting").
    - Any region can be typed in by hand.

**P3**

12. Read scanned slides on the server with PaddleOCR-VL-1.5 or GLM-OCR. Optionally, train a personal LoRA from the user's corrections, using only data whose licence allows it.

**Evaluation plan**
- **Our own golden set:** at least 500 German and English lines, 300 formulas, 60 diagrams, 40 code snippets and 20 tables, from at least 5 writers. Store them as the app's stroke JSON plus gold LaTeX, so they replay through the real pipeline.
- **Public ink data, drawn with our own renderer:**
  - CROHME 2014/16/19/23
  - [MathWriting](https://github.com/google-research/google-research/tree/master/mathwriting) (CC BY-NC-SA 4.0: use only for evaluation)
  - DIDI and FA
  - [fhswf German handwriting](https://huggingface.co/datasets/fhswf/german_handwriting) (AFL-3.0, 10.9k samples, 15 writers)
  - IAM (non-commercial *(unverified)*)
- **Metrics:**
  - Text: character and word error rate.
  - Formulas: exact-match rate, exact match allowing one error, and a rendering-based match (CDM) or a KaTeX-normalised edit distance.
  - Diagrams and tables: F1 for nodes, edges and labels; TEDS for tables.
  - Code: whether it parses, and language accuracy.
  - Speed and memory: median and 95th-percentile latency, peak memory.
- **Gate:** no model or prompt change merges if character error rate rises by more than 0.5 points.

**Avoid:**
- HunyuanOCR and LFM3-VL (licences).
- Proprietary handwriting engines.
- DeTikZify for live use.
- Getting coordinates from the VLM, JSON for plain text lines, and thinking mode.
- Shipping weights trained on non-commercial data (MathWriting, IAM, FC_A).

## Open questions and risks

- No one publishes handwriting benchmarks for Qwen3.5, MiniCPM or PaddleOCR, and German handwriting is untested. The golden set decides.
- Qwen3.5's hybrid attention layers (Gated DeltaNet) are unmeasured on Vulkan, OpenCL and Android. The MTP speed-up is unmeasured too.
- Android: memory pressure, overheating under sustained load, and OpenCL only on recent Adreno GPUs. Phones with Mali or Tensor GPUs fall back to the CPU.
- llama.cpp changes fast. Pin versions and use each OCR model's exact prompt.
- Training-data licences block redistributing fine-tuned weights.
- Not verified: the older formula models' numbers, the Android executable rule, details of Google ML Kit, and what "FCDB" and "DrawnUI" refer to.
- My speed numbers come from this cloud machine, not the user's devices.
