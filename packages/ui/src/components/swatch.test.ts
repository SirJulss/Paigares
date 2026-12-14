import json from '@paigares/design/themes.json';
import { describe, expect, it } from 'vitest';
import { HIGHLIGHTERS, INKS } from '../lib/pens';
import { swatchToken } from './swatch';

describe('swatchToken', () => {
  // Owner decision E8: pickers show the highlighter's bright base colour, also on dark paper,
  // where the band itself is a deep tint (dark yellow read as olive in the beauty round).
  it('shows a highlighter by its bright swatch token', () => {
    expect(swatchToken({ highlighter: 'yellow' })).toBe('var(--hl-yellow-swatch)');
    // Every theme defines the token, with the same value on light and dark.
    const text = JSON.stringify(json);
    for (const highlighter of HIGHLIGHTERS) {
      const values = new Set(
        [...text.matchAll(new RegExp(`"hl-${highlighter}-swatch":"(#[0-9a-f]{6})"`, 'g'))].map(
          (match) => match[1],
        ),
      );
      expect(values.size).toBe(1);
    }
  });

  it('shows an ink by its ink token', () => {
    for (const ink of INKS) {
      expect(swatchToken({ ink })).toBe(`var(--ink-${ink})`);
    }
  });
});
