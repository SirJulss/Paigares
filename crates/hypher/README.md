# hypher, German and English only

A copy of [hypher](https://github.com/typst/hypher) 0.1.8 (MIT or Apache-2.0), which Typst uses to
hyphenate the study PDF. The original embeds patterns for 48 languages. The Slovak ones are under
the GPL and others under licences that are not on our list, and Typst cannot leave them out. So
this copy holds only the two languages Paigares writes: German (MIT) and English (a permissive
notice of its own). Text in another language is set without hyphenation.

- `src/` and `tries/de.bin`, `tries/en.bin` are unchanged; `Cargo.toml` is ours.
- `[patch.crates-io]` in the workspace manifest puts it in the place of the published crate.
- After an update of Typst that asks for a newer hypher, Cargo ignores the patch and only warns.
  The test `crates/export/tests/hyphenation.rs` fails then: copy the new version in the same way.
