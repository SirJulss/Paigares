import { describe, expect, it } from 'vitest';
import { Metrics } from '../metrics';
import { fillOf, type InkTheme } from './theme';

const light: InkTheme = {
  tone: 'light',
  paper: '#fffdf8',
  paperEdge: '#afb1b4',
  ruleMinor: '#e8e7e4',
  ruleMajor: '#d6d6d5',
  ruleMargin: '#c6c7c7',
  ruleDot: '#c4c5c5',
  inks: {
    ink: '#1b1f2a',
    blue: '#1d4fb8',
    red: '#b3261e',
    green: '#146c3c',
    orange: '#9c4a00',
    violet: '#6a35a8',
    teal: '#0b6670',
    grey: '#5b6270',
  },
  highlighters: {
    yellow: '#ffd83d',
    green: '#7ee08f',
    blue: '#7cc0ff',
    pink: '#ff8fc6',
    orange: '#ffaa55',
  },
  highlighterMode: 'multiply',
  highlighterAlpha: { yellow: 0.79, green: 0.54, blue: 0.41, pink: 0.37, orange: 0.43 },
  lasso: '#2f6f6a',
  lassoFill: 'rgba(47, 111, 106, 0.08)',
};
const dark: InkTheme = { ...light, tone: 'dark', highlighterMode: 'opaque' };

describe('fillOf', () => {
  it('resolves inks by id and fills them over the highlighters', () => {
    expect(fillOf(light, 0, 1, [0, 0, 0, 0], 1)).toEqual({
      colour: '#1d4fb8',
      alpha: 1,
      under: false,
      blend: 'source-over',
    });
    // Teal exists for strokes imported from 0.3.
    expect(fillOf(light, 1, 6, [0, 0, 0, 0], 1).colour).toBe('#0b6670');
    // A colour byte this build does not know falls back to the default ink.
    expect(fillOf(light, 1, 9, [0, 0, 0, 0], 1).colour).toBe('#1b1f2a');
  });

  it('draws the highlighter with multiply under the ink on light paper', () => {
    expect(fillOf(light, 3, 16, [0, 0, 0, 0], 1)).toEqual({
      colour: '#ffd83d',
      alpha: 0.79,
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
    expect(fillOf(light, 0, 255, [10, 20, 30, 0], 1).colour).toBe('rgb(10, 20, 30)');
    expect(fillOf(dark, 0, 255, [10, 20, 30, 0], 1).colour).toBe('rgb(225, 235, 245)');
    expect(fillOf(dark, 0, 255, [10, 20, 30, 1], 1).colour).toBe('rgb(10, 20, 30)');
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
