import { describe, expect, it } from 'vitest';
import { Metrics } from '../metrics';
import { papers } from '@paigares/design/themes.json';
import { DEFAULT_HIGHLIGHTER_ALPHA, fillOf, themeOf, type InkTheme } from './theme';

const alphas = Object.fromEntries(
  Object.entries(papers.light.highlighters).map(([id, h]) => [id, h.alpha]),
) as InkTheme['highlighterAlpha'];
const light = themeOf('light', alphas);
const inks = papers.light.tokens;
const dark: InkTheme = { ...light, tone: 'dark', highlighterMode: 'opaque' };

describe('fillOf', () => {
  it('resolves inks by id and fills them over the highlighters', () => {
    expect(fillOf(light, 0, 1, [0, 0, 0, 0], 1)).toEqual({
      colour: inks['ink-blue'],
      alpha: 1,
      under: false,
      blend: 'source-over',
    });
    // Teal exists for strokes imported from 0.3.
    expect(fillOf(light, 1, 6, [0, 0, 0, 0], 1).colour).toBe(inks['ink-teal']);
    // A colour byte this build does not know falls back to the default ink.
    expect(fillOf(light, 1, 9, [0, 0, 0, 0], 1).colour).toBe(inks['ink-ink']);
  });

  it('draws the highlighter with multiply under the ink on light paper', () => {
    expect(fillOf(light, 3, 16, [0, 0, 0, 0], 1)).toEqual({
      colour: inks['hl-yellow'],
      alpha: papers.light.highlighters.yellow.alpha,
      under: true,
      blend: 'multiply',
    });
  });

  it('draws the highlighter as an opaque tint under the ink on dark paper', () => {
    expect(fillOf(dark, 3, 18, [0, 0, 0, 0], 1)).toMatchObject({
      alpha: 1,
      under: true,
      blend: 'source-over',
    });
  });

  it('keeps the pencil see-through and mirrors a custom colour on the other tone', () => {
    expect(fillOf(light, 2, 0, [0, 0, 0, 0], 0.75).alpha).toBe(0.75);
    expect(fillOf(light, 0, 255, [10, 20, 30, 0], 1).colour).toBe('#0a141e');
    expect(fillOf(dark, 0, 255, [10, 20, 30, 0], 1).colour).toBe('#e1ebf5');
    expect(fillOf(dark, 0, 255, [10, 20, 30, 1], 1).colour).toBe('#0a141e');
  });
});

describe('themeOf', () => {
  it('takes every colour from the house paper set of themes.json without CSS', () => {
    for (const tone of ['light', 'dark'] as const) {
      const set = papers[tone].tokens;
      const theme = themeOf(tone);
      expect(theme.paper).toBe(set.paper);
      expect(theme.paperEdge).toBe(set['rule-margin']);
      expect(theme.inks.violet).toBe(set['ink-violet']);
      expect(theme.highlighters.pink).toBe(set['hl-pink']);
      expect(theme.lassoFill).toBe(set['lasso-fill']);
      expect(theme.highlighterMode).toBe(set['hl-mode']);
      expect(theme.highlighterAlpha.green).toBe(DEFAULT_HIGHLIGHTER_ALPHA);
      expect(Object.values(theme.inks).every((c) => c !== '')).toBe(true);
    }
  });

  it('prefers a token the reader returns', () => {
    const theme = themeOf('light', {}, (name) => (name === 'paper' ? 'var-paper' : ''));
    expect(theme.paper).toBe('var-paper');
    expect(theme.ruleDot).toBe(papers.light.tokens['rule-dot']);
  });
});

describe('Metrics', () => {
  it('reports percentiles of the pen events', () => {
    const m = new Metrics();
    expect(m.stats()).toEqual({ events: 0, p50: 0, p95: 0, p99: 0, max: 0 });
    for (let i = 1; i <= 100; i++) m.record(i / 10);
    const s = m.stats();
    expect(s.events).toBe(100);
    expect(s.p50).toBeCloseTo(5, 5);
    expect(s.p95).toBeCloseTo(9.5, 5);
    expect(s.p99).toBeCloseTo(9.9, 5);
    expect(s.max).toBeCloseTo(10, 5);
    m.reset();
    expect(m.stats().events).toBe(0);
  });

  it('keeps the last 4096 events', () => {
    const m = new Metrics();
    for (let i = 0; i < 5000; i++) m.record(i < 904 ? 100 : 1);
    expect(m.stats().events).toBe(5000);
    expect(m.stats().max).toBe(1);
  });
});
