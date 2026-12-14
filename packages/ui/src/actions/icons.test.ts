import icons from 'virtual:paigares/icons';
import { describe, expect, it } from 'vitest';
import { ICONS } from './icons';

describe('the icon set', () => {
  it('has the shapes of every listed icon and nothing else', () => {
    expect(Object.keys(icons).sort()).toEqual([...ICONS].sort());
    for (const name of ICONS) expect(icons[name]?.length, name).toBeGreaterThan(0);
  });

  it('keeps every attribute, digits in names included', () => {
    expect(icons['zoom-in']).toContainEqual([
      'line',
      { x1: '21', x2: '16.65', y1: '21', y2: '16.65' },
    ]);
  });
});
