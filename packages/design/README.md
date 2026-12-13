# @paigares/design

Design tokens for Paigares: the colour themes, generated from upstream palettes by
`cargo xtask themes`, and the non-colour tokens. Components use only the token names from this
package (plan, Designsystem: "Semantische Tokens: nur diese nutzen Komponenten").

## Exports

| Import | Contents |
|---|---|
| `@paigares/design/themes.css` | One `[data-theme="<id>"]` block per variant with every semantic token as `--<token>`, two `[data-paper]` blocks for the course paper tone, and rules for `prefers-contrast: more` and `forced-colors`. Generated. |
| `@paigares/design/themes.json` | The same values for the canvas, the server and the exporter: tokens per variant, inks and highlighters per paper tone (with the highlighter opacity on light paper), the adjusted flag, what the resolver changed, and the source and licence of each palette. Generated. |
| `@paigares/design/tokens.css` | Spacing (4 to 64), radii (8, 12, 16, 2 for paper), type scale (12 to 26 with line heights), weights, fonts, target sizes (48dp with touch or pen, 40px with a mouse only), bars, rows and the main column width, motion (100, 150, 200, 300 ms and the two easings, reduced motion), layers (0, 10, 100, 200, 300, 400). |

## Using the tokens

- Set `data-theme="<id>"` on the root element. Switching a theme is one attribute and one canvas
  redraw; nothing is computed at runtime (no `color-mix()`, no `oklch()`).
- The course paper tone (Kurs-Einstellungen: Wie Thema, Hell, Dunkel): for Hell or Dunkel, set
  `data-paper="light"` or `data-paper="dark"` on the page container. The paper tokens (paper, rules,
  inks, highlighters, TeX view, syntax, diagrams, lasso, focus, selection, search hits, uncertainty
  marks) switch to the house paper set; the chrome around the page stays in the theme. Pages with a
  PDF or photo background always use `data-paper="light"`.
- Inks are stored by id and drawn with the `--ink-*` and `--hl-*` tokens of the page's paper tone:
  ink 0, blue 1, red 2, green 3, orange 4, violet 5, teal 6 (strokes imported from 0.3 only, never
  offered), grey 7; highlighters yellow 16, green 17, blue 18, pink 19, orange 20. On light paper a
  highlighter is drawn under the ink with `multiply` at the opacity given in `themes.json`; on dark
  paper (`--hl-mode: opaque`) the tint is drawn opaque under the ink.
- Exports use the light set; recognition always renders black on white.
- `themes.json` lists the variants in picker order. A variant with `"adjusted": true` gets the label
  "angepasst" / "adjusted" in the theme picker.

## How the themes are built

Three layers, all under `themes/` in the repository:

1. **Palette** (`themes/<family>/palette.toml`): the upstream colours, unchanged, with licence,
   repository, version, commit and the SHA-256 of each file they were copied from. The licence text
   is next to it in `LICENSE`.
2. **Slots** (`themes/slots/<family>.toml`): the palette's own role names mapped to the semantic
   tokens, per variant. A list of names is a list of palette steps in order of preference.
3. **Semantic tokens** (`themes/tokens.toml`): the token registry with groups, kinds and defaults.

The resolver in `crates/xtask` maps slots to tokens, runs the contrast gate below and repairs a
failing pair in this order:

1. a derived tint that is the background of the pair (accent-soft, banner fills, selection, search
   hits) gets a smaller share, down to its floor;
2. the token takes the next palette step from its list;
3. the token's OKLCH lightness moves in steps of 0.001, hue kept, as little as the pair needs.

Every change is logged. A variant is "angepasst" when a theme colour moved by ΔL > 0.02. A move above
ΔL 0.08 needs the owner's decision in `themes/gate.toml`; pending decisions pass the normal check and
fail `--strict`. A hue is never invented: expressions may only refer to palette colours, other tokens,
black and white.

Highlighters: on light paper the resolver starts at the plan's opacity of 0.35 and raises it per
colour until the band reaches 1.3:1 while every ink keeps 4.5:1 on it. On light theme papers darker
than about Y 0.95 that is impossible for the grey ink; there the inks win and the band row is relaxed
for that variant (listed in `themes/gate.toml`). On dark paper a tint that fails moves in lightness
for that theme's paper.

```sh
cargo xtask themes            # resolve, run the gate, write the generated files and the section below
cargo xtask themes --check    # for CI: fail when the gate fails or a generated file differs
cargo xtask themes --strict   # also fail while a decision in themes/gate.toml is pending
cargo xtask themes --verbose  # print every check and every change
```

## Contrast gate

The rows come from the plan (Designsystem, Kontrast-Gate) and ux-design §8.8. Contrast is the WCAG 2
ratio; ΔE is the OKLab distance × 100 after the Machado, Oliveira and Fernandes (2009) simulation at
severity 1.0. Every row blocks the build.

- Text, secondary text, links and the accent used as text: 4.5:1 on bg, surface, raised surfaces,
  accent-soft, selection, banner fills and paper. Text on the accent (also hover and pressed) and on
  danger: 4.5:1.
- Strong borders, focus, status icons, lasso, uncertainty marks, axes and table rules: 3:1 against
  their backgrounds and the paper.
- Each of the 7 inks and legacy teal: 4.5:1 on the paper, on #ffffff and on every highlighter band or
  tint.
- Highlighter band or tint against the paper: 1.3:1.
- Grid rules against the paper: minor 1.15 to 1.35, major 1.4 to 1.8, margin 1.4 to 2.0, dots 1.5 to
  2.0, never above 2.0.
- Paper edge against the desk: 1.5:1.
- Syntax colours on the code background: 4.5:1.
- Theme papers: luminance Y ≥ 0.76 (light) or Y ≤ 0.035 (dark).
- Default pens (ink, blue, red and the yellow marker) pairwise: ΔE ≥ 8 with normal vision and under
  protanopia, deuteranopia and tritanopia, on both paper tones.

APCA is not part of the gate; its licence rules out shipping it (research:design).

## Licences

The house theme is MIT, like the rest of Paigares. The palettes keep their own licences:
Catppuccin (MIT), Gruvbox (MIT/X11), Nord (MIT), Rosé Pine (MIT), Tokyo Night from
folke/tokyonight.nvim (Apache-2.0), Dracula and Alucard (MIT), Kanagawa (MIT). The texts are in
`themes/<family>/LICENSE`.

## Variants and gate results

This section is generated by `cargo xtask themes`.

<!-- generated by cargo xtask themes: start -->

### Variants

19 variants, 11 of them adjusted (a theme colour moved by ΔL > 0.02). "Changes" lists what the resolver did to pass the gate.

| Variant | id | Tone | Adjusted | Changes |
|---|---|---|---|---|
| Paigares Light | `paigares-light` | light | no | marker yellow α 0.79; marker green α 0.54; marker blue α 0.41; marker pink α 0.37; marker orange α 0.43 |
| Paigares Dark | `paigares-dark` | dark | no | none |
| Catppuccin Latte | `catppuccin-latte` | light | yes (angepasst) | border-strong: overlay1 → overlay2; text-muted: subtext0 → subtext1; accent: mauve ΔL 0.03; accent-soft: tint 0.14 → 0.08; warning: yellow → peach; warning: peach ΔL 0.078; success: green ΔL 0.022; warning-soft: tint 0.14 → 0.08; syn-keyword: mauve ΔL 0.003; syn-string: green ΔL 0.121; syn-number: peach ΔL 0.155; syn-comment: overlay2 → subtext1; syn-function: blue ΔL 0.026; syn-type: yellow ΔL 0.186; syn-operator: sky ΔL 0.167; marker yellow α 0.53; marker green α 0.39; marker blue α 0.29; marker pink α 0.25; marker orange α 0.29 |
| Catppuccin Frappé | `catppuccin-frappe` | dark | no | paper: base → mantle; border-strong: overlay1 → overlay2; text-muted: subtext0 → subtext1; accent: mauve ΔL 0.014; marker pink tint ΔL 0.007; marker orange tint ΔL 0.004 |
| Catppuccin Macchiato | `catppuccin-macchiato` | dark | no | none |
| Catppuccin Mocha | `catppuccin-mocha` | dark | no | none |
| Gruvbox Light | `gruvbox-light` | light | yes (angepasst) | paper-edge: bg2 → bg3; border-strong: gray → fg4; text-muted: fg4 → fg3; accent-soft: tint 0.14 → 0.08; syn-string: green ΔL 0.007; syn-comment: gray → fg3; syn-function: green ΔL 0.007; syn-type: yellow ΔL 0.069; marker yellow α 0.61; marker green α 0.37; marker blue α 0.27; marker pink α 0.25; marker orange α 0.31 |
| Gruvbox Dark | `gruvbox-dark` | dark | no | text-muted: fg4 → fg3; accent-soft: tint 0.14 → 0.12; danger: red ΔL 0.013; syn-comment: gray → fg4 |
| Nord | `nord` | dark | yes (angepasst) | border-strong: nord3 → nord4; accent: nord8 ΔL 0.013; accent-soft: tint 0.14 → 0.08; danger: nord11 ΔL 0.099; danger-soft: tint 0.14 → 0.08; syn-keyword: nord9 ΔL 0.051; syn-number: nord15 ΔL 0.065; syn-comment: nord3 → nord4; syn-operator: nord9 ΔL 0.051; marker yellow tint ΔL 0.127; marker green tint ΔL 0.137; marker blue tint ΔL 0.126; marker pink tint ΔL 0.118; marker orange tint ΔL 0.122 |
| Rosé Pine | `rose-pine` | dark | yes (angepasst) | border-strong: muted → subtle; text-muted: subtle ΔL 0.007; accent-soft: tint 0.14 → 0.08; syn-keyword: pine ΔL 0.087; syn-comment: muted → subtle |
| Rosé Pine Moon | `rose-pine-moon` | dark | yes (angepasst) | border-strong: muted → subtle; text-muted: subtle ΔL 0.059; accent-soft: tint 0.14 → 0.08; syn-keyword: pine ΔL 0.036; syn-comment: muted → subtle; syn-comment: subtle ΔL 0.003; syn-operator: subtle ΔL 0.003 |
| Rosé Pine Dawn | `rose-pine-dawn` | light | yes (angepasst) | paper-edge: highlightHigh → muted; border-strong: muted → subtle; text-muted: subtle ΔL 0.045; accent: iris → pine; accent-soft: tint 0.14 → 0.08; danger: love ΔL 0.038; warning: gold ΔL 0.112; warning-soft: tint 0.14 → 0.08; syn-string: gold ΔL 0.204; syn-number: gold ΔL 0.204; syn-comment: muted → subtle; syn-comment: subtle ΔL 0.027; syn-function: rose ΔL 0.138; syn-type: foam ΔL 0.089; syn-operator: subtle ΔL 0.027; marker yellow α 0.8; marker green α 0.54; marker blue α 0.41; marker pink α 0.37; marker orange α 0.43 |
| Tokyo Night | `tokyo-night` | dark | no | danger: red1 → red; syn-comment: comment → fg_dark |
| Tokyo Night Storm | `tokyo-night-storm` | dark | no | danger: red1 → red; syn-comment: comment → fg_dark |
| Dracula | `dracula` | dark | yes (angepasst) | border-strong: Comment ΔL 0.044; text-muted: Comment ΔL 0.148; accent-soft: tint 0.14 → 0.08; syn-comment: Comment ΔL 0.073 |
| Alucard | `alucard` | light | yes (angepasst) | text-muted: Comment ΔL 0.007; accent-soft: tint 0.14 → 0.08; syn-string: Yellow ΔL 0.024; marker yellow α 0.83; marker green α 0.55; marker blue α 0.41; marker pink α 0.37; marker orange α 0.43 |
| Kanagawa Wave | `kanagawa-wave` | dark | yes (angepasst) | border-strong: ui.nontext → ui.special; danger: diag.error → peachRed; syn-comment: syn.comment ΔL 0.061 |
| Kanagawa Dragon | `kanagawa-dragon` | dark | yes (angepasst) | border-strong: ui.nontext → ui.special; danger: diag.error → peachRed; syn-comment: syn.comment ΔL 0.034 |
| Kanagawa Lotus | `kanagawa-lotus` | light | yes (angepasst) | paper-edge: ui.bg_p2 → ui.nontext; border-strong: ui.nontext → ui.special; text-muted: ui.float.fg_border ΔL 0.07; accent: syn.fun ΔL 0.052; accent-soft: tint 0.14 → 0.08; danger: diag.error → lotusRed; danger: lotusRed ΔL 0.026; warning: diag.warning → lotusOrange; warning: lotusOrange ΔL 0.052; success: diag.ok ΔL 0.013; danger-soft: tint 0.14 → 0.08; warning-soft: tint 0.14 → 0.08; syn-string: syn.string ΔL 0.111; syn-number: syn.number ΔL 0.077; syn-comment: syn.comment → ui.float.fg_border; syn-comment: ui.float.fg_border ΔL 0.045; syn-function: syn.fun ΔL 0.027; syn-type: syn.type ΔL 0.068; syn-operator: syn.operator ΔL 0.059; marker yellow α 0.42; marker green α 0.26; marker blue α 0.19; marker pink α 0.17; marker orange α 0.21 |

### Contrast gate

Every row passes for every variant; relaxed band checks are listed under the decisions below. "Worst" is the value closest to the threshold.

| Row | Threshold | Checks | Worst | Where |
|---|---|---|---|---|
| Text, muted text, links, accent as text (on bg, surface, raised, accent-soft, selection, banners, paper) | >= 4.5:1 | 456 | 4.5 | nord: link on surface-raised |
| Text on accent (also hover and pressed) and on danger | >= 4.5:1 | 76 | 4.5 | rose-pine-dawn: text-on-danger on danger |
| Borders, focus, status icons, lasso, uncertainty marks, axes against their backgrounds and paper | >= 3:1 | 475 | 3 | catppuccin-latte: success on surface |
| Each of the 7 inks and legacy teal on the paper, on #ffffff (light) and on every highlighter band or tint | >= 4.5:1 | 1200 | 4.5 | gruvbox-light: ink-grey on hl-orange band on paper |
| Highlighter band or tint against the paper (and #ffffff) | >= 1.3:1 | 125 (30 relaxed) | 1.3 | rose-pine-dawn: hl-yellow band on paper |
| Grid rules against paper: minor 1.15-1.35, major 1.4-1.8, margin 1.4-2.0, dots 1.5-2.0 | <= 2.0:1 | 76 | 1.43 | paigares-light: rule-major on paper |
| Paper edge against the desk | >= 1.5:1 | 19 | 1.52 | kanagawa-wave: paper-edge on desk |
| Syntax colours on the code background | >= 4.5:1 | 133 | 4.5 | nord: syn-keyword on pv-code-bg |
| Theme paper luminance: light Y >= 0.76, dark Y <= 0.035 | Y >= 0.76 / <= 0.035 | 19 | 0.0341 | nord: paper luminance Y |
| Default pens (ink, blue, red, yellow marker) pairwise, with normal vision and under protanopia, deuteranopia, tritanopia | ΔE >= 8 | 76 | 15.75 | paigares-dark: ink-ink / ink-red with deuteranopia |

### Decisions for the owner

Recorded in `themes/gate.toml`. Pending entries pass the normal check and fail `--strict`.

- catppuccin-latte (approved): syn-* moves by ΔL 0.186: green, peach, yellow and sky reach 2.2 to 2.8:1 on mantle; 4.5:1 for code darkens them, hues kept; approved by the owner on 2026-12-13
- catppuccin-latte (approved): highlighter bands below 1.3:1: paper base has Y 0.879; the bands reach about 1.2:1; approved by the owner on 2026-12-13
- gruvbox-light (approved): highlighter bands below 1.3:1: paper light0 has Y 0.875; the bands reach about 1.2:1; approved by the owner on 2026-12-13
- nord (approved): danger moves by ΔL 0.099: nord11 reaches 2.1:1 as an icon on nord2, and neither dark (3.1:1) nor light text (3.6:1) reaches 4.5:1 on it; it gets lighter and keeps dark text; approved by the owner on 2026-12-13
- nord (approved): hl-* moves by ΔL 0.137: nord0 paper (Y 0.034) is too light for the house marker tints: lighter tints would push the dark inks below 4.5:1, so the tints get darker than the paper; approved by the owner on 2026-12-13
- rose-pine (approved): syn-keyword moves by ΔL 0.087: pine reaches 3.2:1 as keyword colour on surface; 4.5:1 needs a lighter pine, close to the pine of Moon; approved by the owner on 2026-12-13
- rose-pine-dawn (approved): warning moves by ΔL 0.112: gold reaches 1.9 to 2.2:1 on the Dawn backgrounds; a 3:1 warning icon needs a darker gold; approved by the owner on 2026-12-13
- rose-pine-dawn (approved): syn-* moves by ΔL 0.204: gold, rose and foam reach 2.1 to 3.1:1 on base; 4.5:1 for code darkens them, hues kept; approved by the owner on 2026-12-13
- dracula (approved): text-muted moves by ΔL 0.148: Comment reaches 2.5 to 3.4:1 as secondary text; the plan lists Dracula as angepasst and ux-design §8.3 derives its muted colour
- kanagawa-lotus (approved): syn-* moves by ΔL 0.111: lotusGreen reaches 2.9:1 as string colour on lotusWhite2; 4.5:1 needs a darker green; approved by the owner on 2026-12-13
- kanagawa-lotus (approved): highlighter bands below 1.3:1: paper lotusWhite3 has Y 0.825; the bands reach about 1.13:1; approved by the owner on 2026-12-13

<!-- generated by cargo xtask themes: end -->
