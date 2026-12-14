// The colours the engine draws with. They come from the theme tokens of @paigares/design:
// the UI reads them from CSS (themeFromCss) or from themes.json and hands them over. Ink is
// stored by id and resolved here, per paper tone.

import type { HighlighterId, InkId } from '@paigares/api';
import { highlighters, papers } from '@paigares/design/themes.json';

/** Colours of paper, rules, inks and highlighters for one paper tone, as CSS colours. */
export interface InkTheme {
  /** The tone of the paper; decides how a custom colour is shown. */
  tone: 'light' | 'dark';
  paper: string;
  paperEdge: string;
  ruleMinor: string;
  ruleMajor: string;
  ruleMargin: string;
  ruleDot: string;
  inks: Record<InkId, string>;
  highlighters: Record<HighlighterId, string>;
  /**
   * `multiply`: highlighters are drawn under the ink with `multiply` at
   * {@link highlighterAlpha} (light paper). `opaque`: as opaque tints under the ink (dark
   * paper).
   */
  highlighterMode: 'multiply' | 'opaque';
  /** Opacity per highlighter on light paper (themes.json, `highlighters.<id>.alpha`). */
  highlighterAlpha: Record<HighlighterId, number>;
  lasso: string;
  lassoFill: string;
}

/** Ink ids by colour byte (stroke format v1). */
export const INK_BY_CODE: readonly (InkId | undefined)[] = [
  'ink',
  'blue',
  'red',
  'green',
  'orange',
  'violet',
  'teal',
  'grey',
];

/** Highlighter ids by colour byte minus 16. */
export const HIGHLIGHTER_BY_CODE: readonly HighlighterId[] = [
  'yellow',
  'green',
  'blue',
  'pink',
  'orange',
];

/** The plan's opacity for highlighters on light paper, where the theme gives none (themes.json). */
export const DEFAULT_HIGHLIGHTER_ALPHA: number = highlighters.light.alpha;

type PaperTone = 'light' | 'dark';
type PaperTokens = Readonly<Record<string, string | undefined>>;

/**
 * The house paper set of `tone` from themes.json: what the canvas draws with where no CSS
 * applies (unit tests, a worker without a document). The page edge is a theme token, not a
 * paper token; without CSS it takes the paper's margin rule.
 */
function paperTokens(tone: PaperTone): PaperTokens {
  const set = papers[tone].tokens as PaperTokens;
  return { ...set, 'paper-edge': set['rule-margin'] };
}

/**
 * Reads the theme from the CSS custom properties of @paigares/design (`--paper`, `--ink-blue`,
 * `--hl-yellow`, …) as they apply to `element`: the page container, so a course's paper tone
 * (`data-paper`) is respected. `highlighterAlpha` comes from themes.json, where the resolver
 * raised it per colour; CSS does not carry it. A token CSS does not set comes from the house
 * paper set in themes.json.
 */
export function themeFromCss(
  element: Element,
  highlighterAlpha: Partial<Record<HighlighterId, number>> = {},
): InkTheme {
  const style = getComputedStyle(element);
  const css = (name: string) => style.getPropertyValue(`--${name}`).trim();
  const tone: PaperTone = (css('hl-mode') || 'multiply') === 'opaque' ? 'dark' : 'light';
  return themeOf(tone, highlighterAlpha, css);
}

/**
 * The theme of a paper tone from themes.json alone, or with `read` (a CSS token reader)
 * taking precedence per token. Nothing is computed: every colour is a resolved token.
 */
export function themeOf(
  tone: PaperTone,
  highlighterAlpha: Partial<Record<HighlighterId, number>> = {},
  read: (name: string) => string = () => '',
): InkTheme {
  const fallback = paperTokens(tone);
  const token = (name: string) => read(name) || fallback[name] || '';
  const ink = (id: InkId) => token(`ink-${id}`);
  const hl = (id: HighlighterId) => token(`hl-${id}`);
  const alpha = (id: HighlighterId) => highlighterAlpha[id] ?? DEFAULT_HIGHLIGHTER_ALPHA;
  return {
    tone,
    paper: token('paper'),
    paperEdge: token('paper-edge'),
    ruleMinor: token('rule-minor'),
    ruleMajor: token('rule-major'),
    ruleMargin: token('rule-margin'),
    ruleDot: token('rule-dot'),
    inks: {
      ink: ink('ink'),
      blue: ink('blue'),
      red: ink('red'),
      green: ink('green'),
      orange: ink('orange'),
      violet: ink('violet'),
      teal: ink('teal'),
      grey: ink('grey'),
    },
    highlighters: {
      yellow: hl('yellow'),
      green: hl('green'),
      blue: hl('blue'),
      pink: hl('pink'),
      orange: hl('orange'),
    },
    highlighterMode: tone === 'dark' ? 'opaque' : 'multiply',
    highlighterAlpha: {
      yellow: alpha('yellow'),
      green: alpha('green'),
      blue: alpha('blue'),
      pink: alpha('pink'),
      orange: alpha('orange'),
    },
    lasso: token('lasso'),
    lassoFill: token('lasso-fill'),
  };
}

/** How a stroke is filled. */
export interface Fill {
  colour: string;
  /** 0 to 1. */
  alpha: number;
  /** Drawn under the ink (highlighters). */
  under: boolean;
  /** Canvas composite operation while filling. */
  blend: 'source-over' | 'multiply';
}

/** A custom colour for the paper tone: its lightness is mirrored on the other tone. */
function customColour(custom: readonly number[], tone: 'light' | 'dark'): string {
  let [r = 0, g = 0, b = 0] = custom;
  const pickedOnDark = custom[3] === 1;
  if (pickedOnDark !== (tone === 'dark')) {
    // Mirror the lightness and keep the hue: add the same amount to every channel.
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    const shift = 255 - max - min;
    r += shift;
    g += shift;
    b += shift;
  }
  // The stroke format stores the custom colour as RGB bytes; written as #rrggbb.
  const byte = (v: number) => (v & 255).toString(16).padStart(2, '0');
  return `#${byte(r)}${byte(g)}${byte(b)}`;
}

/**
 * The fill of a stroke: `tool` and `colour` are the stroke format's codes (`colour` after a
 * style override), `opacity` comes from the render profile.
 */
export function fillOf(
  theme: InkTheme,
  tool: number,
  colour: number,
  custom: readonly number[],
  opacity: number,
): Fill {
  const highlighter = tool === 3;
  let css: string;
  let alpha = opacity;
  if (colour >= 16 && colour <= 20) {
    const id = HIGHLIGHTER_BY_CODE[colour - 16] as HighlighterId;
    css = theme.highlighters[id];
    if (highlighter && theme.highlighterMode === 'multiply') alpha = theme.highlighterAlpha[id];
  } else if (colour === 255) {
    css = customColour(custom, theme.tone);
    if (highlighter && theme.highlighterMode === 'multiply') alpha = DEFAULT_HIGHLIGHTER_ALPHA;
  } else {
    css = theme.inks[INK_BY_CODE[colour] ?? 'ink'];
    if (highlighter && theme.highlighterMode === 'multiply') alpha = DEFAULT_HIGHLIGHTER_ALPHA;
  }
  return {
    colour: css,
    alpha,
    under: highlighter,
    blend: highlighter && theme.highlighterMode === 'multiply' ? 'multiply' : 'source-over',
  };
}
