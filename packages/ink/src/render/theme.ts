// The colours the engine draws with. They come from the theme tokens of @paigares/design:
// the UI reads them from CSS (themeFromCss) or from themes.json and hands them over. Ink is
// stored by id and resolved here, per paper tone.

import type { HighlighterId, InkId } from '@paigares/api';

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

/** The plan's opacity for highlighters on light paper, where the theme gives none. */
export const DEFAULT_HIGHLIGHTER_ALPHA = 0.35;

/**
 * Reads the theme from the CSS custom properties of @paigares/design (`--paper`, `--ink-blue`,
 * `--hl-yellow`, …) as they apply to `element`: the page container, so a course's paper tone
 * (`data-paper`) is respected. `highlighterAlpha` comes from themes.json, where the resolver
 * raised it per colour; CSS does not carry it.
 */
export function themeFromCss(
  element: Element,
  highlighterAlpha: Partial<Record<HighlighterId, number>> = {},
): InkTheme {
  const style = getComputedStyle(element);
  const token = (name: string, fallback: string) =>
    style.getPropertyValue(`--${name}`).trim() || fallback;
  const mode = token('hl-mode', 'multiply') === 'opaque' ? 'opaque' : 'multiply';
  const dark = mode === 'opaque';
  const ink = (id: InkId, light: string, darkTone: string) =>
    token(`ink-${id}`, dark ? darkTone : light);
  const hl = (id: HighlighterId, light: string, darkTone: string) =>
    token(`hl-${id}`, dark ? darkTone : light);
  const alpha = (id: HighlighterId) => highlighterAlpha[id] ?? DEFAULT_HIGHLIGHTER_ALPHA;
  return {
    tone: dark ? 'dark' : 'light',
    paper: token('paper', dark ? '#1f2125' : '#fffdf8'),
    paperEdge: token('paper-edge', dark ? '#4d4d4d' : '#afb1b4'),
    ruleMinor: token('rule-minor', dark ? '#333538' : '#e8e7e4'),
    ruleMajor: token('rule-major', dark ? '#434446' : '#d6d6d5'),
    ruleMargin: token('rule-margin', dark ? '#4b4c4e' : '#c6c7c7'),
    ruleDot: token('rule-dot', dark ? '#444648' : '#c4c5c5'),
    inks: {
      ink: ink('ink', '#1b1f2a', '#ebe9e4'),
      blue: ink('blue', '#1d4fb8', '#8fb5ff'),
      red: ink('red', '#b3261e', '#ff958c'),
      green: ink('green', '#146c3c', '#7ed79c'),
      orange: ink('orange', '#9c4a00', '#f2ab63'),
      violet: ink('violet', '#6a35a8', '#c9a9ff'),
      teal: ink('teal', '#0b6670', '#6fd3da'),
      grey: ink('grey', '#5b6270', '#a9afb9'),
    },
    highlighters: {
      yellow: hl('yellow', '#ffd83d', '#494003'),
      green: hl('green', '#7ee08f', '#1e4b2a'),
      blue: hl('blue', '#7cc0ff', '#1d4266'),
      pink: hl('pink', '#ff8fc6', '#5d2e45'),
      orange: hl('orange', '#ffaa55', '#5c3510'),
    },
    highlighterMode: mode,
    highlighterAlpha: {
      yellow: alpha('yellow'),
      green: alpha('green'),
      blue: alpha('blue'),
      pink: alpha('pink'),
      orange: alpha('orange'),
    },
    lasso: token('lasso', dark ? '#5fb3a9' : '#2f6f6a'),
    lassoFill: token('lasso-fill', 'rgba(47, 111, 106, 0.08)'),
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
  return `rgb(${r}, ${g}, ${b})`;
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
