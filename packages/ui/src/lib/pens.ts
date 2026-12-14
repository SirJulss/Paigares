// The four saved pens: names, colours and widths for the bar, the pen popover and Einstellungen.
// Colours are tokens of @paigares/design (`--ink-<id>`, `--hl-<id>`); widths are stored in 0.01
// page units, and an A4 page is 1000 units = 210 mm wide.

import type { HighlighterId, InkId, PenColour, PenPreset, Tool } from '@paigares/api';
import { m } from '@paigares/i18n/messages';
import { getLocale } from '@paigares/i18n/runtime';
import type { IconName } from '../actions/icons';

export const TOOLS: readonly Tool[] = ['fountain', 'ballpoint', 'pencil', 'highlighter'];
/** The inks a person can pick; teal exists only for notes imported from 0.3. */
export const INKS: readonly InkId[] = ['ink', 'blue', 'red', 'green', 'orange', 'violet', 'grey'];
export const HIGHLIGHTERS: readonly HighlighterId[] = ['yellow', 'green', 'blue', 'pink', 'orange'];

const MM_PER_WIDTH = 210 / 1000 / 100;

/** Width steps of the slider per tool, in stored units. */
export const WIDTH_RANGE: Readonly<Record<Tool, { min: number; max: number; step: number }>> = {
  fountain: { min: 100, max: 1000, step: 20 },
  ballpoint: { min: 80, max: 600, step: 20 },
  pencil: { min: 80, max: 800, step: 20 },
  highlighter: { min: 1200, max: 4800, step: 100 },
};

/** The width a tool starts with when the pen switches to it. */
export const DEFAULT_WIDTH: Readonly<Record<Tool, number>> = {
  fountain: 240,
  ballpoint: 160,
  pencil: 200,
  highlighter: 2400,
};

export function widthInMm(width: number): number {
  return width * MM_PER_WIDTH;
}

export function toolIcon(tool: Tool): IconName {
  switch (tool) {
    case 'fountain':
      return 'pen-tool';
    case 'ballpoint':
      return 'pen';
    case 'pencil':
      // Band and baseline, so the pencil does not look like the ballpoint's plain pen.
      return 'pencil-line';
    case 'highlighter':
      return 'highlighter';
  }
}

export function toolName(tool: Tool): string {
  switch (tool) {
    case 'fountain':
      return m.tool_fountain();
    case 'ballpoint':
      return m.tool_ballpoint();
    case 'pencil':
      return m.tool_pencil();
    case 'highlighter':
      return m.tool_highlighter();
  }
}

const INK_NAMES: Record<InkId, () => string> = {
  ink: m.ink_ink,
  blue: m.ink_blue,
  red: m.ink_red,
  green: m.ink_green,
  orange: m.ink_orange,
  violet: m.ink_violet,
  grey: m.ink_grey,
  teal: m.ink_teal,
};

const HIGHLIGHTER_NAMES: Record<HighlighterId, () => string> = {
  yellow: m.highlighter_yellow,
  green: m.highlighter_green,
  blue: m.highlighter_blue,
  pink: m.highlighter_pink,
  orange: m.highlighter_orange,
};

export function colourName(colour: PenColour): string {
  return 'ink' in colour ? INK_NAMES[colour.ink]() : HIGHLIGHTER_NAMES[colour.highlighter]();
}

/** The CSS token of a colour. */
export function colourToken(colour: PenColour): string {
  return 'ink' in colour ? `var(--ink-${colour.ink})` : `var(--hl-${colour.highlighter})`;
}

/**
 * The colour of a pen's dot (Einstellungen): the ink itself, or the highlighter's bright base
 * colour, the same on light and dark, because the dark band would not read as its name (owner
 * decision E8). A theme without the swatch token falls back to the band.
 */
export function dotColour(colour: PenColour): string {
  return 'ink' in colour
    ? `var(--ink-${colour.ink})`
    : `var(--hl-${colour.highlighter}-swatch, var(--hl-${colour.highlighter}))`;
}

export function sameColour(a: PenColour, b: PenColour): boolean {
  return 'ink' in a
    ? 'ink' in b && a.ink === b.ink
    : 'highlighter' in b && a.highlighter === b.highlighter;
}

/**
 * "Füller, Tinte"; in English sentence case, "Fountain pen, ink": the colour names stand alone
 * elsewhere (pickers, legends) and start with a capital there, German nouns keep theirs.
 */
export function penSummary(pen: PenPreset): string {
  const colour = colourName(pen.colour);
  return m.pen_summary({
    tool: toolName(pen.tool),
    colour: getLocale() === 'en' ? colour.toLowerCase() : colour,
  });
}

/** The pen with another tool: the Marker takes a highlighter colour, the others an ink. */
export function withTool(pen: PenPreset, tool: Tool): PenPreset {
  if (tool === pen.tool) return pen;
  const wasMarker = pen.tool === 'highlighter';
  const isMarker = tool === 'highlighter';
  const colour: PenColour =
    wasMarker === isMarker ? pen.colour : isMarker ? { highlighter: 'yellow' } : { ink: 'ink' };
  const range = WIDTH_RANGE[tool];
  const width =
    wasMarker === isMarker
      ? Math.min(range.max, Math.max(range.min, pen.width))
      : DEFAULT_WIDTH[tool];
  return { tool, colour, width };
}
