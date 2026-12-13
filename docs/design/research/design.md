# Design system, minimalism and themes: research for the Paigares rebuild

**How this was done.** I read every palette value and licence below from the upstream source file or npm tarball during this session. I computed all contrast values myself: the WCAG 2.x ratio, APCA Lc using the apca-w3 0.1.9 constants, colour-blindness with the Machado 2009 matrices, and colour distances in OKLab.

The recommendations follow the installed UI skills: VectorLab's colour-palette, typography, spacing, motion, reduced-motion, anti-slop, icon-buttons and viewports (https://github.com/VectorLabAU/skills), plus frontend-design. They also follow the project's own beauty rubric (`.claude/agents/schoenheitsbewerter.md`), so the later beauty rounds measure against the same rules.

**What I could not check.** The shared web-search budget ran out partway through. w3.org, w3c.github.io, draculatheme.com and the npm CDNs were blocked. Points I could not verify are marked *unverified*.

## Findings

### 1. Measured problems in today's UI (`/home/user/kladde/static/`)
- **Ink is stored as hex** (`static/js/ink.js`), and only the default ink adapts to the paper.
  - Coloured ink on the dark paper `#23262c`: blue 2.17:1, purple 2.25, red 2.70, green 3.46, teal 3.68. AA for text needs 4.5:1.
  - On the light paper `#fffdf8`: green 4.31, teal 4.05, grey 3.76, orange 3.22, pencil 2.51.
- **Dark highlighter.** It uses `screen` at α 0.28, which canvas blends in gamma space. The default ink on the highlight band stays at 5.7–6.6:1, but blue hex ink on it falls to 1.02–1.18:1.
- **Status and secondary colours.**
  - Dark `--bad #b3413a` is 3.1:1 on bg and 2.9:1 on panels, so error text fails AA.
  - Light `--muted #6b7079` is 4.4:1 on `--bg`.
- **Style debt against the installed skills.**
  - `--shadow` uses alpha 0.45; the colour-palette skill caps light-mode shadows at 0.08.
  - Popover headings are 11.5 px uppercase. That is below the 12 px floor, and all-caps labels are a template tell according to frontend-design.
  - The app background `#f4f2ed` sits next to the "AI cream" `#F4F1EA` that frontend-design names.
- **Worth keeping.**
  - Paper rules: grid 1.25:1, lines 1.40, dots 1.62 on light paper; 1.32/1.52/1.84 on dark.
  - Recognition marks are ≥3.19:1 on both papers.
  - 44 px touch targets.
  - The page is the dominant surface.

### 2. Palettes and licences (verified at source)

| Family, licence | Variants: background → text | Accent and status slots | Source |
|---|---|---|---|
| **Catppuccin**, MIT | Latte `#eff1f5`→`#4c4f69`; Frappé `#303446`→`#c6d0f5`; Macchiato `#24273a`→`#cad3f5`; Mocha `#1e1e2e`→`#cdd6f4`. Each has 26 colours: crust/mantle/base, surface0–2, overlay0–2, subtext0–1, text and 14 accents. | Mocha: mauve `#cba6f7`, blue `#89b4fa`, lavender `#b4befe`, red `#f38ba8`, yellow `#f9e2af`, green `#a6e3a1`. Latte: `#8839ef #1e66f5 #7287fd #d20f39 #df8e1d #40a02b` | palette.json v1.8.0, https://github.com/catppuccin/palette; roles: https://github.com/catppuccin/catppuccin/blob/main/docs/style-guide.md |
| **Gruvbox**, MIT/X11 | Dark hard/medium/soft `#1d2021`/`#282828`/`#32302f`→`#ebdbb2`. Light `#f9f5d7`/`#fbf1c7`/`#f2e5bc`→`#3c3836`. Background ramp bg1–4: `#3c3836 #504945 #665c54 #7c6f64`; gray `#928374` | Dark ("bright"): `#fb4934 #b8bb26 #fabd2f #83a598 #d3869b #8ec07c #fe8019`. Light ("faded"): `#9d0006 #79740e #b57614 #076678 #8f3f71 #427b58 #af3a03` | https://github.com/morhetz/gruvbox/blob/master/colors/gruvbox.vim |
| **Nord**, MIT, dark only | nord0–3 `#2e3440 #3b4252 #434c5e #4c566a`; nord4–6 `#d8dee9 #e5e9f0 #eceff4` | Frost `#8fbcbb #88c0d0 #81a1c1 #5e81ac`; Aurora `#bf616a #d08770 #ebcb8b #a3be8c #b48ead` | https://github.com/nordtheme/nord/blob/develop/src/nord.css |
| **Rosé Pine**, MIT | Main base/surface/overlay `#191724 #1f1d2e #26233a`→`#e0def4`; subtle `#908caa`; highlight med/high `#403d52 #524f67`. Moon `#232136 #2a273f #393552`. Dawn `#faf4ed #fffaf3 #f2e9e1`→`#575279` | Main: love `#eb6f92`, gold `#f6c177`, pine `#31748f`, foam `#9ccfd8`, iris `#c4a7e7`. Dawn: `#b4637a #ea9d34 #286983 #56949f #907aa9` | @rose-pine/palette 4.0.1 (npm). The Neovim port deviates: its Dawn text is `#464261`. |
| **Tokyo Night**, MIT (original VS Code theme) / Apache-2.0 (folke's palettes, including Day) | Night `#1a1b26` (bg_dark `#16161e`, highlight `#292e42`)→`#c0caf5` (fg_dark `#a9b1d6`). Storm `#24283b`. Day `#e1e2e7` (`#d0d5e3`)→`#3760bf` | Night: `#7aa2f7 #bb9af7 #9ece6a #e0af68 #ff9e64 #f7768e`. Day: `#2e7de9 #9854f1 #587539 #8c6c3e #b15c00 #f52a65` | https://github.com/enkia/tokyo-night-vscode-theme, https://github.com/folke/tokyonight.nvim |
| **Solarized**, MIT | base03…base3 `#002b36 #073642 #586e75 #657b83 #839496 #93a1a1 #eee8d5 #fdf6e3` | `#b58900 #cb4b16 #dc322f #d33682 #6c71c4 #268bd2 #2aa198 #859900` | https://github.com/altercation/solarized |
| **Dracula**, MIT | `#282a36`→`#f8f8f2`; current line `#44475a`; comment `#6272a4`. Alucard `#fffbeb`→`#1f1f1f`; selection `#cfcfde`; comment `#6c664b` | `#8be9fd #50fa7b #ffb86c #ff79c6 #bd93f9 #ff5555 #f1fa8c`. Alucard: `#036a96 #14710a #a34d14 #a3144d #644ac9 #cb3a2a #846e15` | https://github.com/dracula/dracula-theme |
| **Everforest**, MIT | Dark hard/medium/soft `#272e33 #2d353b #333c43`→`#d3c6aa`. Light `#fffbef #fdf6e3 #f3ead3`→`#5c6a72` | Dark: `#e67e80 #e69875 #dbbc7f #a7c080 #83c092 #7fbbb3 #d699b6`. Light: `#f85552 #f57d26 #dfa000 #8da101 #35a77c #3a94c5 #df69ba` | https://github.com/sainnhe/everforest |
| **Kanagawa**, MIT | Wave `#1f1f28`→`#dcd7ba`; Dragon `#181616`→`#c5c9c5`; Lotus `#f2ecbc`→`#545464` | Wave: `#7e9cd8 #957fb8 #98bb6c #e6c384 #e46876 #ffa066` | https://github.com/rebelot/kanagawa.nvim (colors.lua, themes.lua) |
| **One Dark / One Light**, MIT | `#282c34`→`#abb2bf`; `#fafafa`→`#383a42` (defined in HSL) | Dark: `#61afef #c678dd #98c379 #e06c75 #d19a66 #e5c07b`. Light: `#4078f2 #a626a4 #50a14f #e45649 #b76b01` | https://github.com/atom/atom/tree/master/packages/one-dark-syntax |
| **GitHub (Primer)**, MIT | Light `#ffffff`/`#f6f8fa`, border `#d1d9e0`→`#1f2328`, muted `#59636e`. Dark `#0d1117`/`#151b23`, border `#3d444d`→`#f0f6fc`, muted `#9198a1` | Light: `#0969da #1a7f37 #9a6700 #d1242f`. Dark: `#4493f8 #3fb950 #d29922 #f85149` | @primer/primitives 11.10.1 |
| **Ayu**, MIT | Light `#f8f9fa`→`#5c6166`; Mirage `#1f2430`→`#cccac2`; Dark `#0d1017`→`#bfbdb6` | Accent `#f29718` / `#ffcc66` / `#e6b450` | npm ayu 9.1.0 |

### 3. Mapping the palettes onto semantic tokens

**Core tokens.**
- `bg`: home/library canvas
- `surface`: toolbars, sidebars, cards
- `raised`: popovers, menus, dialogs
- `border`: decorative hairline
- `border-strong`: inputs, toggles, checkboxes; must be ≥3:1
- `text`, `muted`, `accent`, `on-accent`, `danger`, `warning`, `success`, `focus`, `selection`

**Derived at build time only:** `accent-soft` (the active-tool chip), `hover`, `pressed`, `scrim`.

**Rule:** use the slot the palette's own documentation gives for each role. Catppuccin's style guide, for example, says "On Accent: Base" and selection = overlay2 at 20–30 %. Kanagawa's roles come from `themes.lua`: bg_m1, bg_p1, bg_visual. Never invent a hue.

| Token | Catppuccin | Gruvbox | Nord | Rosé Pine | Tokyo Night | Dracula | Kanagawa |
|---|---|---|---|---|---|---|---|
| bg | base | bg0 (h/m/s) | nord0 | base | bg | bg | bg |
| surface | mantle | dark: bg0_h; light: bg0_s | nord1 | surface | bg_dark | derived (`#21222c`, *unverified*) | bg_m1 |
| raised | surface0 (Latte: base) | bg1 (light: bg0_h) | nord2 | overlay (Dawn: surface) | bg_highlight | current line | bg_p1 |
| border / border-strong | surface1 / overlay1 (3.40:1; Latte: overlay2 3.25) | bg2 / gray (3.16; light dark4 3.87) | nord3 / derived | highlight high / subtle | fg_gutter / dark5 (3.22) | current line / comment (3.03) | bg_p2 / derived |
| text / muted | text / subtext1 | fg1 / fg3 | nord6 / nord4 | text / subtle | fg / fg_dark | fg / derived | fg / fg_dim |
| accent / on-accent | mauve / crust (Latte: base) | yellow (light: faded blue) / bg0 | nord8 / nord0 | iris (Dawn: pine) / base | blue / bg | purple / bg | crystalBlue / bg |
| status | red / yellow / green | red / orange / green | nord11 / 13 / 14 | love / gold / foam | red / yellow / green | red / orange / green | waveRed / roninYellow / springGreen |
| focus / selection | lavender (Latte: accent) / overlay2 at 25 % | blue / bg2 | nord8 / nord2 | iris / highlight med | blue / `#283457` | pink / `#44475a` | crystalBlue / bg_visual |

**Contrast gate.** `text`, `muted` and `accent` must reach ≥4.5:1 on `bg`, `surface` and `raised`. Status colours must reach ≥3:1 as icons; the message itself stays in `text`.

- **Pass unchanged:** Catppuccin Macchiato and Mocha; Gruvbox Light; Rosé Pine Main; Tokyo Night and Storm; Alucard; GitHub Light and Dark.
- **Small nudges.** Prefer the next palette step; otherwise shift OKLCH lightness only. ΔL is given in brackets.
  - Catppuccin Latte: mauve 4.45 → `#8738ee` (.002); subtext0 3.73 → subtext1 `#5c5f77`; lavender as focus 2.81 → use the accent instead.
  - Catppuccin Frappé: muted 4.26 → `#aab2d3` (.016); mauve 4.30 → `#cfa2eb` (.014).
  - Gruvbox Dark: fg4 on bg1 4.17 → fg3.
  - Nord: nord8 on nord2 4.31 → `#8cc4d4` (.012).
  - Rosé Pine Moon: subtle on overlay 3.61 → `#a29ebc` (.058).
  - Rosé Pine Dawn: subtle 4.02 → `#716d8b` (.026); iris 3.47 → use pine.
  - Kanagawa Lotus: muted 3.73 → `#646155` (.044); accent 4.02 → `#466193` (.026).
  - Dracula: purple on the current-line colour 3.79 → `#cea4ff` (.054).
- **Large changes that alter the theme's character:**
  - Dracula comment used as muted: 1.94 → `#a3b5eb` (.218).
  - Solarized Light: body text base00 3.64; base1 2.18. Solarized Dark: base01 2.42.
  - Tokyo Night Day: accent 2.74 (ΔL .118).
  - Everforest Light: green 2.42 (.156); grey2 2.77.
  - Ayu Light: accent 2.2:1. Ayu muted is 3.2–3.6 in all three variants.
- **Status icons below 3:1:** Latte yellow 2.15, green 2.75, peach 2.45; Dawn gold 2.05; Nord red on nord2 2.11; Dracula red on the current-line colour 2.91; Lotus orange 2.66, green 2.85.
- **APCA disagrees in dark mode.**
  - Solarized Dark body text is Lc 40 and One Dark is Lc 56, although WCAG 2 gives them 4.7:1 and 6.6:1.
  - Muted text in dark themes sits at Lc 41–59: Rosé Pine 41, Gruvbox 45, GitHub Dark 46, Mocha 56, Tokyo Night 59.

### 4. Desk, paper, rules and ink

**How other apps do it.**
- tldraw stores 13 colour names and resolves them per light/dark theme ([TLColorStyle.ts](https://github.com/tldraw/tldraw/blob/main/packages/tlschema/src/styles/TLColorStyle.ts)). Its licence is source-available, so take the idea, not the code.
- Excalidraw puts `invert(93%) hue-rotate(180deg)` on the whole canvas ([constants.ts](https://github.com/excalidraw/excalidraw/blob/master/packages/common/src/constants.ts)). That also inverts photos and slides and costs an extra GPU filter pass.
- Saber has an "Invert notes in dark mode" setting plus a per-image "invertible" flag ([prefs.dart](https://github.com/saber-notes/saber/blob/main/lib/data/prefs.dart)).
- How GoodNotes, Notability and OneNote handle this is *unverified*.

**A verified ink set.** Each id has one value for light paper and one for dark paper. "Worst" is the lowest contrast across 11 light and 20 dark theme papers.

| id | Light paper | Worst | Dark paper | Worst |
|---|---|---|---|---|
| ink | `#1b1f2a` | 12.7 | `#ebe9e4` | 10.2 |
| blue | `#1d4fb8` | 5.67 | `#8fb5ff` | 5.99 |
| red | `#b3261e` | 5.05 | `#ff958c` | 5.82 |
| green | `#146c3c` | 5.01 | `#7ed79c` | 7.09 |
| orange | `#9c4a00` | 4.78 | `#f2ab63` | 6.32 |
| violet | `#6a35a8` | 6.04 | `#c9a9ff` | 6.22 |
| teal | `#0b6670` | 5.16 | `#6fd3da` | 7.04 |
| grey | `#5b6270` | 4.74 | `#a9afb9` | 5.58 |

- **Paper luminance rule.** The worst papers were Tokyo Night Day `#e1e2e7` (luminance Y 0.762) and Frappé `#303446` (Y 0.035). Contrast changes in one direction only as paper luminance moves, so this holds exactly: any light paper with Y ≥ 0.76 and any dark paper with Y ≤ 0.035 keeps all eight inks ≥4.5:1.
- **Theme hues as ink on the theme's own paper.** This works in dark themes: Mocha 7/7, Tokyo Night 7/7, Gruvbox Dark, Rosé Pine and Kanagawa Wave 6/7. It fails in light themes: Gruvbox Light 4/7, Latte 2/7. Nord gets 4/7.
- **Highlighter on light paper.** `multiply` at α 0.35 in gamma space gives bands of 1.13–1.23:1 on white, and every ink stays ≥4.97:1 on them. On `#e1e2e7` paper the grey ink drops to 3.9.
- **Highlighter on dark paper.** Today's `screen` blend drops the proposed grey ink to 3.45–3.97. Opaque dark tints drawn *under* the ink (OKLCH L 0.37, C 0.075) keep every ink ≥4.54:1 and are 1.5–1.6:1 against `#1f2125`:

  | Highlighter | Tint |
  |---|---|
  | yellow | `#494003` |
  | green | `#1e4b2a` |
  | blue | `#1d4266` |
  | pink | `#5d2e45` |
  | orange | `#5c3510` |

- **Colour blindness.** These inks merge in simulation: deuteranopia red/orange (ΔE_OK 0.9), protanopia teal/grey (0.5), tritanopia green/teal (1.4). I searched every subset: every 6-ink subset has a pair at ≤1.4. The best subset that contains both blue and red reaches only 2.8.
- **Rules (paper lines).** Minor lines 1.15–1.35:1, major and margin lines 1.4–1.8, dots 1.5–1.9, and never above 2:1. Desk against paper can be as low as 1.14:1 (Mocha crust vs base), so the page needs a 1 px edge.
- **Light page in dark UI.** `#fffdf8` on `#111214` is an 18.4:1 slab, which means glare in a dark lecture hall. Imported slides are white anyway, though.

### 5. Contrast requirements

**WCAG 2.2** (source files: https://github.com/w3c/wcag/tree/main/guidelines/sc)
- 1.4.3: text 4.5:1, large text 3:1.
- 1.4.11: 3:1 for control boundaries, states, focus indicators and graphics people need.
- 2.4.11 Focus Not Obscured (AA): sticky bars and bottom sheets must not cover the focused control.
- 2.4.13 Focus Appearance (AAA): an indicator at least as large as a 2 px perimeter, with a 3:1 change between states.
- 2.5.7 Dragging Movements (AA): page reorder and lasso-move need a way that works without dragging. Drawing itself counts as essential.
- 2.5.8 Target Size: 24×24 CSS px at AA. The project's 44 px rule matches Apple's 44 pt (Material uses 48 dp; both from memory). The viewports skill wrongly calls 44 px "WCAG 2.1 AA".

**APCA** (docs inside the apca-w3 0.1.9 package)

| Lc | Use |
|---|---|
| 90 | preferred for body text |
| 75 | minimum for body text |
| 60 | other text people need to read |
| 45 | headlines, fine icons |
| 30 | placeholder, disabled text, solid icons |
| 15 | dividers |

The package licence ("Limited W3 License") allows use only in WCAG web-content tools. Other uses fall under AGPL-3, the code may not be modified, users must stay on the latest version, and the name "APCA" is restricted. That rules out shipping it inside an MIT app. APCA's status in the current WCAG 3 draft is *unverified*.

### 6. Icons, type and assets
- **Icons** (counted from the npm tarballs):
  - Lucide 1.91.0, ISC: 2,184 icons, 2,509 names including aliases; 24 px grid, 2 px stroke. It has pen, pencil, highlighter, eraser, lasso-select, ruler, hand, sigma, square-function, radical, workflow, network, git-fork, binary, braces, table, list-tree, chart-spline, waypoints and pilcrow.
  - Phosphor 2.1.1, MIT: 1,512 icons × 6 weights.
  - Tabler 3.58.0, MIT: 5,579 outline + 1,373 filled; includes sitemap, schema, binary-tree, math-function.
- **UI font:** Inter 4.1, OFL-1.1 (inter-ui 4.1.1). The full variable woff2 is 352 KB, the Latin subset with all axes about 100 KB, and the Latin weight-only file 48 KB (@fontsource-variable/inter). Inter has a Display cut. `system-ui` costs nothing but looks different on Cantarell, Segoe, Roboto and SF. JetBrains Mono (OFL-1.1) covers code.
- **Typeset preview:** KaTeX 0.19.1 is MIT, and its fonts are MIT too (https://github.com/KaTeX/katex-fonts). The 20 woff2 files total 260 KB and the JS 273 KB. It provides KaTeX_Main and KaTeX_Typewriter, which give the Computer Modern look. Today's build vendors 0.16.22.
- **Alternative:** Temml 0.14.1 (MIT, 169 KB minified) outputs native MathML with a 9.4 KB font, or with Latin Modern Math (~380 KB per its README).
- **OFL serif options:** STIX Two Text/Math, Libertinus Serif/Math, Source Serif 4, Noto Sans Math. Latin Modern uses the GUST font licence (*unverified*).

### 7. What feels calm and premium, and what reads as slop
- **Calm:**
  - The page takes ≥60 % of the screen, chrome ≤30 %, and the accent ≤10 % (active tool, selection, focus).
  - One of everything: one accent, one icon set, one UI font family, one radius scale, one way of showing depth.
  - Shared edges and one control height per input type.
  - Motion only in response to the user's own action, never on ink, pan or zoom.
  - Status shown as a word plus a small dot.
  - Rarely used things live behind one menu. The rubric's budget is 8 visible controls on phones, 14 on tablets, 18 on desktop.
- **Slop tells:**
  - Gradient or glass (`backdrop-filter`) panels; neon glows.
  - ✨ "AI magic" icons, emoji used as icons, cartoon empty states.
  - Pastel pills around static metadata; tracked all-caps eyebrow labels.
  - Identical cards with the same grey shadow; a radius of 24 px or more on everything.
  - Cream + serif + terracotta; `#111` used in place of a designed ink colour.
  - A "→" appended to buttons.

## Recommendations for the rebuild

**P0: foundation**
1. **Themes are data, resolved at build time.**
   - One file per family holding: id, appearance, licence, source URL, raw palette, slot map and overrides.
   - A resolver maps slots to tokens, runs the gate, and fixes failures by trying the next palette step first, then an OKLCH lightness shift. It logs ΔL; anything above 0.08 needs a human decision.
   - The resolver can be the Rust crate `palette` 0.7.7 (MIT OR Apache-2.0) or `culori` 4.0.2 (MIT).
   - It emits one CSS file containing all themes (a few KB gzipped) and a JSON table for the canvas and the server.
   - No runtime `color-mix()` or `oklch()`: WebKitGTK support for them is *unverified*.
2. **Make the contrast gate block CI.**
   - Text tokens ≥4.5:1 on all three surfaces.
   - border-strong, focus, icons and recognition marks ≥3:1.
   - Every ink, including on a highlight, ≥4.5:1 on every paper.
   - APCA only as an advisory report from a dev tool that is not shipped.
3. **Store ink semantically.**
   - Pen ids: `ink, blue, red, green, orange, violet, teal, grey`. Highlighter ids: `yellow, green, blue, pink, orange`.
   - Custom colours store `{hex, tone}` and are lightness-flipped for the other paper tone.
   - Migrate today's eight hex values to these ids.
   - Recognition always renders black on white. Exports always use the light/print set.
4. **Paper tone per notebook:**
   - Options: Theme (the default), Light or Dark. Notebooks created from a PDF default to Light.
   - On Theme paper, resolve an ink id to the theme's hue if it passes 4.5:1 and stays ΔE_OK ≥8 from the other inks. Otherwise shift that hue's lightness, and only then fall back to the generic set.
   - Draw highlights on a layer under the ink: multiply on light paper, opaque tints on dark. Lower α on papers with Y below 0.85.
5. **Note tokens:**
   - `desk, paper, paper-edge, rule-minor, rule-major, rule-margin`
   - `ink.*`: 8 × 2 tones; `highlight.*`: 5 × 2 tones
   - `lasso` (= accent)
   - `region.text|math|table|diagram|code`
   - `preview.paper|ink|link|code-bg`: the preview uses the notebook's paper tone, so both halves look like the same sheet.
6. **House theme (verified):**

   | Token | Light | Dark |
   |---|---|---|
   | desk | `#e8e8e6` | `#111214` |
   | bg | `#f5f5f4` | `#17181b` |
   | surface | `#fbfbfa` | `#1d1f23` |
   | raised | `#ffffff` | `#25272c` |
   | border | `#e2e2df` | `#2f3238` |
   | border-strong | `#868b94` (3.14) | `#6b7280` (3.09) |
   | text | `#1d2433` (14.2) | `#e6e4df` (11.8) |
   | muted | `#5f6470` (5.43, Lc 74) | `#b4b9c1` (7.6, Lc 61) |
   | accent | `#2f6f6a` (5.34; white on it 5.83) | `#5fb3a9` (6.05) |
   | on-accent | `#ffffff` | `#0f1a19` |
   | danger | `#b3261e` | `#f2766b` |
   | warning | `#9c5700` | `#e0a24a` |
   | success | `#1f7a45` | `#5fc08a` |
   | paper | `#fffdf8` | `#1f2125` |

   Light status colours are ≥4.9:1 and dark ones ≥5.4:1. Warmth lives only in the paper; the teal accent keeps the product away from the default blue/purple look.

**P1: themes and assets**

7. **v1 themes: 8 families, 19 variants.**
   - Paigares Light/Dark
   - Catppuccin Latte, Frappé, Macchiato, Mocha
   - Gruvbox Light/Dark, with a soft/medium/hard option
   - Nord
   - Rosé Pine Main, Moon, Dawn
   - Tokyo Night Night and Storm
   - Dracula and Alucard
   - Kanagawa Wave, Dragon, Lotus

   **v1.1:** Tokyo Night Day, Solarized (labelled "AA-adjusted"), Everforest, One Dark/Light, GitHub, Ayu.

   **Settings UI:** Appearance (Auto/Light/Dark), plus a "Light theme" picker and a "Dark theme" picker. Show the choices as cards with a paper-and-ink sample.
8. **Icons:** Lucide only, shipped as a sprite of the roughly 60 icons actually used. 20 px glyph, 1.75 px stroke, 44 px square buttons with a tooltip, keyboard shortcut and `aria-label`.
9. **Type:**
   - Preload the Inter Latin variable font. Weights 400/500/600 only.
   - Sizes: 12 (meta only), 14 (menus), 16 (body), 18/20/23 (headings).
   - Tabular numbers for page counters and times.
   - Load KaTeX fonts lazily with the preview. The typeset document is exempt from the 3-weight rule.
10. **Spacing, radius and elevation:**
    - Spacing 4/8/12/16/24/32/48/64.
    - Radius 6 (inputs), 8 (buttons), 12 (popovers, dialogs), 16 (top corners of bottom sheets); fully round only for swatches and toggles; paper corners 2.
    - Elevation: L1 is a 1 px border. L2 adds `0 4px 12px rgba(0,0,0,.06)`. L3 adds `0 8px 24px rgba(0,0,0,.08)` plus a scrim of .5–.7. In dark mode, use an inset top highlight instead of shadows.
11. **Motion:**
    - Durations 100/150/200/300 ms; enter with `cubic-bezier(.16,1,.3,1)`, exit with `cubic-bezier(.7,0,.84,0)`; animate transform and opacity only.
    - Ink, pan and zoom get no easing at all.
    - Reduced motion → instant changes or opacity only; no shimmer.
    - `prefers-contrast: more` → muted = text and border = border-strong.
    - `forced-colors` (WebView2) → use system colours.
12. **Performance:** no `backdrop-filter`, no CSS filters on the canvas. Switching theme = flipping one attribute plus one canvas redraw. Ink colour lookup is O(1).

**P2: process**

13. **Beauty rounds per theme.** Run the full `schoenheit` matrix for the Paigares themes. For every other variant, take a tablet and a phone shot and attach the generated contrast report. A theme ships only at ≥9/10.
14. **Later:** a per-theme accent choice (Catppuccin has 14 accents), a colour-blind-tuned ink set, and high-contrast variants.
15. **Licences:** add each palette's licence to THIRD_PARTY_NOTICES. folke's Tokyo Night palettes are Apache-2.0.

**Avoid:** CSS-filter dark mode; storing ink as hex; using status colours as text in light themes; a theme editor in v1; mixing icon sets; shadows above 0.08 alpha; text below 12 px; shipping apca-w3.

## Open questions and risks
- **WebKitGTK support.** I could not check which WebKitGTK versions the Linux targets ship, or whether they support `color-mix`, `oklch`, relative colours and `forced-colors`. Resolving everything at build time avoids depending on them.
- **Default paper tone.** Dark paper in dark themes is the default here, but notebooks of white slides argue for light. This needs testing in a real lecture: glare, OLED battery, and notebooks that mix PDFs and handwriting.
- **"AA-adjusted" themes may disappoint purists.** This affects Solarized, Dracula's muted colour, Tokyo Night Day, Everforest Light and Ayu. For each one, decide whether to ship it, label it, or skip it.
- **Colour blindness.** No 6+ ink set stays fully distinguishable, so naming colours in tooltips and `aria-label` is mandatory, and the set should be tested with colour-blind students.
- **Highlighters.** Dark tints lose visibility on lighter dark papers (Frappé: 1.14–1.23:1). α on tinted light papers needs a visual review.
- **APCA.** Its place in WCAG 3 and whether its licence permits CI use are open. WCAG 2.2 stays the legal baseline.
- **Unverified items:** the GUST licence of Latin Modern, Dracula's extra background shades, the behaviour of proprietary note apps, and the Apple/Material target sizes.
- **QA load.** 19 variants × 4 viewports is a lot of screenshots. A strict automated gate lets the beauty rounds focus on layout instead of colour.
