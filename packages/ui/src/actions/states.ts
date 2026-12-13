// The resting states the registry gate covers, each in its fullest form: Redo already in its
// reserved slot, the 0.3 import row shown. A new screen adds its states here.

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
export const OPEN_VIOLATIONS: readonly OpenViolation[] = [
  {
    rule: 'budget',
    state: 'Übungsblatt, mittel',
    reason:
      'The plan gives the medium and expanded bar 11 controls at rest and 12 with Redo. ' +
      '"Abgeben" in the sheet header counts too (Zählregel: every tappable element at rest), so ' +
      'the exercise sheet has 13. Either one bar action moves into ⋮ on the sheet, or the owner ' +
      'exempts the sheet header. Decided when the sheet screen is designed (block M4, release 0.6).',
  },
];

export const REST_STATES: readonly RestState[] = [
  {
    name: 'Bibliothek, erster Start, kompakt',
    ctx: { screen: 'library', width: 'compact', empty: true, legacyNotes: true },
  },
  {
    name: 'Bibliothek, erster Start, mittel',
    ctx: { screen: 'library', width: 'medium', empty: true, legacyNotes: true },
  },
  {
    name: 'Bibliothek, erster Start, breit',
    ctx: { screen: 'library', width: 'expanded', empty: true, legacyNotes: true },
  },
  {
    name: 'Vorlesung, kompakt, Lesen',
    ctx: { screen: 'editor', width: 'compact', mode: 'read' },
  },
  {
    name: 'Vorlesung, kompakt, Schreiben',
    ctx: { screen: 'editor', width: 'compact', mode: 'write', canRedo: true },
  },
  {
    name: 'Vorlesung, mittel',
    ctx: { screen: 'editor', width: 'medium', canRedo: true },
  },
  {
    name: 'Vorlesung, breit',
    ctx: { screen: 'editor', width: 'expanded', canRedo: true },
  },
  {
    name: 'Übungsblatt, mittel',
    ctx: { screen: 'sheet', width: 'medium', canRedo: true },
  },
  {
    name: 'Karten lernen, Vorderseite',
    ctx: { screen: 'study', width: 'compact' },
  },
  {
    name: 'Karten lernen, Rückseite',
    ctx: { screen: 'study', width: 'compact', revealed: true },
  },
];

/** The plan's gestures and the action that is each one's visible alternative. */
export const GESTURES: readonly Gesture[] = [
  { id: 'pinch', action: 'zoom.in' },
  { id: 'two-finger-tap', action: 'edit.undo' },
  { id: 'three-finger-tap', action: 'edit.redo' },
  { id: 'scribble', action: 'tool.eraser' },
  { id: 'hold-to-snap', action: 'sel.straighten' },
  { id: 'eraser-end', action: 'tool.eraser' },
  { id: 'barrel-button', action: 'tool.eraser' },
  { id: 'margin-mark', action: 'sel.mark' },
  { id: 'long-press', action: 'edit.paste' },
  { id: 'drag-selection', action: 'sel.move' },
];
