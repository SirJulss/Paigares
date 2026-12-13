# Spikes

Code of the time-boxed spikes (`docs/spikes.md`). Each folder is a record of how a measurement was made: it is kept as it ran, never ships, and is not part of the Rust or JavaScript workspace. CI does not build, lint or test it. Large inputs and outputs (fonts, vendored packages, build trees, result files) stay outside the repository; each spike's results file says where they came from and how to make them again. The measured values and the decision go into the spike's ADR.

| Spike | Folder | Result | ADR |
| --- | --- | --- | --- |
| SP-PDF | [`sp-pdf/`](sp-pdf/) | passed with the own formula converter, 13.12.2026 | [ADR-0015](../docs/adr/0015-typesetting.md) |
