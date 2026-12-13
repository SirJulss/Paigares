import { getLocale, overwriteGetLocale } from '@paigares/i18n/runtime';
import { afterEach, describe, expect, it } from 'vitest';
import { dotColour, penSummary, sameColour, TOOLS, toolIcon, widthInMm, withTool } from './pens';

const initialLocale = getLocale();
afterEach(() => overwriteGetLocale(() => initialLocale));

describe('pens', () => {
  it('converts stored widths to millimetres', () => {
    expect(widthInMm(240)).toBeCloseTo(0.504);
    expect(widthInMm(2400)).toBeCloseTo(5.04);
  });

  it('gives the Marker a highlighter colour and the other tools an ink', () => {
    const pen = { tool: 'fountain', colour: { ink: 'red' }, width: 240 } as const;
    expect(withTool(pen, 'highlighter')).toEqual({
      tool: 'highlighter',
      colour: { highlighter: 'yellow' },
      width: 2400,
    });
    expect(withTool(pen, 'ballpoint')).toEqual({
      tool: 'ballpoint',
      colour: { ink: 'red' },
      width: 240,
    });
    expect(withTool(withTool(pen, 'highlighter'), 'pencil').colour).toEqual({ ink: 'ink' });
  });

  it('compares colours by kind and id', () => {
    expect(sameColour({ ink: 'blue' }, { ink: 'blue' })).toBe(true);
    expect(sameColour({ ink: 'blue' }, { highlighter: 'blue' })).toBe(false);
  });

  it('names a pen by tool and colour', () => {
    expect(penSummary({ tool: 'fountain', colour: { ink: 'ink' }, width: 240 })).toMatch(/, /);
  });

  it('writes English summaries in sentence case and keeps German nouns', () => {
    overwriteGetLocale(() => 'en');
    expect(
      penSummary({ tool: 'highlighter', colour: { highlighter: 'yellow' }, width: 2400 }),
    ).toBe('Highlighter, yellow');
    expect(penSummary({ tool: 'fountain', colour: { ink: 'ink' }, width: 240 })).toBe(
      'Fountain pen, ink',
    );
    overwriteGetLocale(() => 'de');
    expect(
      penSummary({ tool: 'highlighter', colour: { highlighter: 'yellow' }, width: 2400 }),
    ).toBe('Marker, Gelb');
    expect(penSummary({ tool: 'fountain', colour: { ink: 'ink' }, width: 240 })).toBe(
      'Füller, Tinte',
    );
  });

  it('gives a highlighter dot its bright base colour, falling back to the band (E8)', () => {
    expect(dotColour({ highlighter: 'yellow' })).toBe('var(--hl-yellow-swatch, var(--hl-yellow))');
    expect(dotColour({ ink: 'blue' })).toBe('var(--ink-blue)');
  });

  it('gives every tool its own icon', () => {
    expect(new Set(TOOLS.map(toolIcon)).size).toBe(TOOLS.length);
    // Ballpoint and pencil looked alike as pen and pencil (beauty round of 13 December 2026).
    expect(toolIcon('ballpoint')).toBe('pen');
    expect(toolIcon('pencil')).toBe('pencil-line');
  });
});
