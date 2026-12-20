import { getLocale, overwriteGetLocale } from '@paigares/i18n/runtime';
import { afterEach, describe, expect, it } from 'vitest';
import {
  dotColour,
  highlighterStyle,
  highlighterSummary,
  PEN_KINDS,
  penStyle,
  penSummary,
  sameColour,
  toolIcon,
  widthInMm,
  withKind,
} from './pens';

const initialLocale = getLocale();
afterEach(() => overwriteGetLocale(() => initialLocale));

describe('pens', () => {
  it('converts stored widths to millimetres', () => {
    expect(widthInMm(240)).toBeCloseTo(0.504);
    expect(widthInMm(2400)).toBeCloseTo(5.04);
  });

  it('keeps the ink when the Stift changes its kind and moves the width into its range', () => {
    const pen = { kind: 'fountain', ink: 'red', width: 1000 } as const;
    expect(withKind(pen, 'ballpoint')).toEqual({ kind: 'ballpoint', ink: 'red', width: 600 });
    expect(withKind(pen, 'pencil')).toEqual({ kind: 'pencil', ink: 'red', width: 800 });
    expect(withKind({ ...pen, width: 240 }, 'pencil').width).toBe(240);
    expect(withKind(pen, 'fountain')).toBe(pen);
  });

  it('draws the Stift with its ink and the Textmarker with its colour', () => {
    expect(penStyle({ kind: 'pencil', ink: 'grey', width: 200 })).toEqual({
      tool: 'pencil',
      colour: { ink: 'grey' },
      width: 200,
    });
    expect(highlighterStyle({ colour: 'pink', width: 3000 })).toEqual({
      tool: 'highlighter',
      colour: { highlighter: 'pink' },
      width: 3000,
    });
  });

  it('compares colours by kind and id', () => {
    expect(sameColour({ ink: 'blue' }, { ink: 'blue' })).toBe(true);
    expect(sameColour({ ink: 'blue' }, { highlighter: 'blue' })).toBe(false);
  });

  it('writes English summaries in sentence case and keeps German nouns', () => {
    overwriteGetLocale(() => 'en');
    expect(penSummary({ kind: 'fountain', ink: 'ink', width: 240 })).toBe('Fountain pen, ink');
    expect(highlighterSummary({ colour: 'yellow', width: 2400 })).toBe('Yellow');
    overwriteGetLocale(() => 'de');
    expect(penSummary({ kind: 'fountain', ink: 'ink', width: 240 })).toBe('Füller, Tinte');
    expect(penSummary({ kind: 'ballpoint', ink: 'red', width: 160 })).toBe('Kugelschreiber, Rot');
    expect(highlighterSummary({ colour: 'yellow', width: 2400 })).toBe('Gelb');
  });

  it('gives a highlighter dot its bright base colour, falling back to the band (E8)', () => {
    expect(dotColour({ highlighter: 'yellow' })).toBe('var(--hl-yellow-swatch, var(--hl-yellow))');
    expect(dotColour({ ink: 'blue' })).toBe('var(--ink-blue)');
  });

  it('gives every kind and the Textmarker its own icon', () => {
    const icons = [...PEN_KINDS, 'highlighter' as const].map(toolIcon);
    expect(new Set(icons).size).toBe(4);
    // Ballpoint and pencil looked alike as pen and pencil (beauty round of 13 December 2026).
    expect(toolIcon('ballpoint')).toBe('pen');
    expect(toolIcon('pencil')).toBe('pencil-line');
  });
});
