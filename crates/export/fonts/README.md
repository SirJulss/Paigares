# Fonts of the study PDF

Embedded into `paigares-export` (feature `pdf`) and into every study PDF, unmodified.

| File | Source | Licence | SHA-256 |
| --- | --- | --- | --- |
| `LibertinusSerif-Regular.otf`, `-Italic`, `-Bold`, `-BoldItalic` | crate `typst-assets` 0.15.1, `files/fonts/` | OFL-1.1 (`LICENSE-LibertinusSerif.txt`) | `fcf06307…c733`, `9a393d63…4c24`, `02649142…7b64`, `47a66525…57ce` |
| `NewCMMath-Book.otf` | crate `typst-assets` 0.15.1, `files/fonts/` | GUST Font License (`LICENSE-NewCMMath.txt`) | `2ea09ebc…cd95` |
| `AtkinsonHyperlegibleMono-Regular.otf`, `-Bold` | googlefonts/atkinson-hyperlegible-next-mono, commit 154d5036, `fonts/otf/` | OFL-1.1 (`LICENSE-AtkinsonHyperlegibleMono.txt`) | `ccc9c3d7…998d`, `d0894a3a…56c2` |

The text font is Libertinus Serif until NewCM10-Book (CLAUDE.md §6) can be fetched from CTAN and pinned; the change is the list in `src/fonts.rs`.
