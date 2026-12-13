# themes

Source data for the Paigares colour themes. `cargo xtask themes` turns it into
`packages/design/generated/themes.css` and `themes.json`; see `packages/design/README.md` for how
the app uses them and for the current gate results.

## Layout

| Path | Layer | Contents |
|---|---|---|
| `index.toml` | | The families in picker order and the default light and dark variants |
| `<family>/palette.toml` | 1, palette | Upstream colours, unchanged, with licence, repository, version, commit and the SHA-256 of every file they were copied from |
| `<family>/LICENSE` | | The upstream licence text |
| `slots/<family>.toml` | 2 and 3, slots | Per variant: the palette's role names (`[variant.slots]`, where the palette needs them) and the token map (`[tokens]`, `[variant.tokens]`) |
| `tokens.toml` | 3, semantic tokens | Every token with group, kind, defaults and whether it follows the paper tone |
| `gate.toml` | | Decisions the contrast gate needs from the owner |
| `paigares/palette.toml` | 1 | The house theme, the 8 inks and the 5 highlighters (project values, MIT) |

Upstream values were copied by script from the files named in each `palette.toml`, never typed by
hand. Expressions in the slot files may only name palette colours, other tokens, black and white,
so no hue is invented; everything the resolver changes is logged with its ΔL.

Personal names and e-mail addresses are not recorded here. Where an upstream copyright line names a
person (Nord, Kanagawa), `LICENSE` names the project or GitHub account instead and links the
original file with its SHA-256; release notices quote the original.

## Adding a variant or a family

1. Copy the palette into `<family>/palette.toml` with a script, pinned to a tag or commit, with the
   file's SHA-256, and add the licence text.
2. Map the palette's own role names to the tokens in `slots/<family>.toml`. Follow the palette's
   documentation for each role and list fallback palette steps in order (`["subtext0",
   "subtext1"]`). Name the source of the roles in `roles`.
3. Add the family to `index.toml` and run `cargo xtask themes`. If the resolver moves a colour by
   ΔL > 0.08, or a light paper cannot hold a 1.3:1 highlighter band, it stops and asks for an entry
   in `gate.toml`: that is the owner's decision (plan, Designsystem).
4. Commit the regenerated files; CI runs `cargo xtask themes --check`.
