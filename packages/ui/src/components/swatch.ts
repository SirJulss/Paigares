// What a colour picker shows for a pen colour. Inks show themselves; highlighters show their
// bright base colour (`--hl-<id>-swatch`, the same on light and dark), because the dark band is
// a deep tint that would not read as its name (owner decision E8). Every swatch keeps its
// border-strong ring, which gives it 3:1 against the surface where the colour alone does not.
import type { PenColour } from '@paigares/api';

export function swatchToken(colour: PenColour): string {
  return 'ink' in colour ? `var(--ink-${colour.ink})` : `var(--hl-${colour.highlighter}-swatch)`;
}
