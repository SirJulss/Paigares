// The resting states the registry gate covers, each in its fullest form: Redo already in its
// reserved slot. A new screen adds its states here.

import type { Gesture, Violation } from './budget';
import type { RestState } from './types';

/** A violation of the registry rules that the gate knows about and the owner has to decide. */
export interface OpenViolation {
  rule: Violation['rule'];
  state: string;
  reason: string;
}

/**
 * Known violations, each waiting for a decision. The registry test fails on any other violation
 * and on an entry here that no longer occurs, so this list only shrinks.
 */
export const OPEN_VIOLATIONS: readonly OpenViolation[] = (['mittel', 'breit'] as const).map(
  (width) => ({
    rule: 'budget',
    state: `Vorlesung, Reinschrift offen, ${width}`,
    reason:
      'Beides with Wiederholen counts 13: the bar still has Stift 1 to 4. The bar of 19.12.2026 ' +
      '(owner decision 1: Stift and Textmarker; editor.md) brings it to 12 with "+"; until it is ' +
      'built, the resting panel without Wiederholen is at 12.',
  }),
);

const widths = ['compact', 'medium', 'expanded'] as const;
const names = { compact: 'kompakt', medium: 'mittel', expanded: 'breit' } as const;

export const REST_STATES: readonly RestState[] = widths.flatMap((width) => [
  {
    name: `Bibliothek, erster Start, ${names[width]}`,
    ctx: { screen: 'library', width, empty: true },
  },
  { name: `Bibliothek, ${names[width]}`, ctx: { screen: 'library', width } },
  { name: `Kurs, ${names[width]}`, ctx: { screen: 'course', width } },
  {
    name: `Vorlesung, ${names[width]}`,
    ctx: { screen: 'editor', width, canRedo: true, hasClipboard: true },
  },
  {
    name: `Vorlesung, Reinschrift offen, ${names[width]}`,
    ctx: {
      screen: 'editor',
      width,
      canRedo: true,
      hasClipboard: true,
      panel: width === 'compact' ? 'sheet' : 'open',
    },
  },
  { name: `Einstellungen, ${names[width]}`, ctx: { screen: 'settings', width } },
  { name: `Papierkorb, ${names[width]}`, ctx: { screen: 'trash', width, hasItems: true } },
  { name: `Verbinden, ${names[width]}`, ctx: { screen: 'pair', width } },
  {
    name: `Verbinden, Heimserver geprüft, ${names[width]}`,
    ctx: { screen: 'pair', width, identified: true },
  },
  { name: `Verbinden, verbunden, ${names[width]}`, ctx: { screen: 'pair', width, paired: true } },
]);

/** The plan's gestures in Test 1 and the action that is each one's visible alternative. */
export const GESTURES: readonly Gesture[] = [
  { id: 'pinch', action: 'zoom.in' },
  { id: 'two-finger-tap', action: 'edit.undo' },
  { id: 'three-finger-tap', action: 'edit.redo' },
  { id: 'eraser-end', action: 'tool.eraser' },
  { id: 'barrel-button', action: 'tool.eraser' },
  { id: 'drag-selection', action: 'sel.move' },
];
