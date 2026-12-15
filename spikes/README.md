# Spikes

Code of the time-boxed spikes (`docs/spikes.md`). Each folder is a record of how a measurement was made: it is kept as it ran, never ships, and is not part of the Rust or JavaScript workspace. CI does not build, lint or test it. Large inputs and outputs (fonts, vendored packages, build trees, result files) stay outside the repository; each spike's results file says where they came from and how to make them again. The measured values and the decision go into the spike's ADR.

| Spike | Folder | Result | ADR |
| --- | --- | --- | --- |
| SP-PDF | [`sp-pdf/`](sp-pdf/) | passed with the own formula converter, 13.12.2026 | [ADR-0015](../docs/adr/0015-typesetting.md) |
| SP-LORO | [`sp-loro/`](sp-loro/) | passed on R1, 15.12.2026; the Android open time waits for a device | [ADR-0006](../docs/adr/0006-crdt-and-doc-granularity.md), [ADR-0032](../docs/adr/0032-text-co-editing.md) |
