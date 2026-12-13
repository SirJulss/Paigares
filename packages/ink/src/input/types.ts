// Pen and touch input (architecture §3 and §10). One InkEngine sits on top of per-platform input
// sources: the DOM's pointer events (Windows, Android, browsers), the GTK helper on Linux (WebKitGTK
// drops pen type, pressure and eraser) and the Android plugin (S Pen button, edge exclusion).
// Only the sources in this directory may import @tauri-apps/api.

import type { InputCaps } from '@paigares/api';

/** Values per pen sample in {@link PenBatch.s}: x, y, pressure, tiltX, tiltY, time. */
export const PEN_STRIDE = 6;

/** Values per touch sample in {@link TouchBatch.s}: x, y, contact width, contact height, time. */
export const TOUCH_STRIDE = 5;

/** A run of pen (or mouse) samples, delivered at most every 8 ms. */
export interface PenBatch {
  phase: 'hover' | 'down' | 'move' | 'up' | 'cancel';
  /** Pointer id; stays the same from down to up. */
  id: number;
  tool: 'pen' | 'eraser' | 'mouse' | 'touch';
  /** The barrel (side) button is held: erase while held. */
  barrel: boolean;
  /**
   * {@link PEN_STRIDE} values per sample: x and y in CSS px relative to the attached element,
   * pressure 0 to 1, tiltX and tiltY in degrees, time in ms on the `performance.now()` clock.
   * Coalesced samples are included; nothing is dropped.
   */
  s: Float32Array;
  /** At most one frame of predicted samples, same layout; drawn live, never stored. */
  predicted?: Float32Array;
}

/** A run of samples of one finger contact. */
export interface TouchBatch {
  phase: 'down' | 'move' | 'up' | 'cancel';
  /** Pointer id of this contact. */
  id: number;
  /**
   * {@link TOUCH_STRIDE} values per sample: x, y, contact width and height in CSS px (palm
   * rejection drops contacts over 35 px), time in ms on the `performance.now()` clock.
   */
  s: Float32Array;
}

/** Receives input from a source. Called synchronously from the source's event handlers. */
export interface InputSink {
  pen(batch: PenBatch): void;
  touch(batch: TouchBatch): void;
  /** The pen came near the screen or left it; touch is ignored while near and 500 ms after. */
  proximity(near: boolean, tool: 'pen' | 'eraser'): void;
}

/** A platform's pen and touch input. */
export interface InputSource {
  readonly kind: 'dom' | 'gtk' | 'android';
  /** What this source has seen of the hardware so far. */
  readonly caps: InputCaps;
  /** Starts delivering input for `element` to `sink`; the returned function stops it. */
  attach(element: HTMLElement, sink: InputSink): () => void;
}
