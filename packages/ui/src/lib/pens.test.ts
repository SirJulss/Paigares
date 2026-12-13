import { describe, expect, it } from 'vitest';
import { penSummary, sameColour, TOOLS, toolIcon, widthInMm, withTool } from './pens';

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

  it('gives every tool its own icon', () => {
    expect(new Set(TOOLS.map(toolIcon)).size).toBe(TOOLS.length);
    // Ballpoint and pencil looked alike as pen and pencil (beauty round of 13 December 2026).
    expect(toolIcon('ballpoint')).toBe('pen');
    expect(toolIcon('pencil')).toBe('pencil-line');
  });
});
