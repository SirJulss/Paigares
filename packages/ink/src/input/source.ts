// Input sources of the ink engine (architecture §3 and §10; docs/api/test1.md, "Pen input").
//
// The engine gets pen, eraser, touch and mouse samples through one interface, wherever they come
// from:
// - `pointer`: DOM Pointer Events with coalesced and predicted events (Windows, browsers, and
//   Linux whenever the pen helper is off or reports no pen);
// - `gtk`: the Linux pen helper (crates/plugin-pen-gtk), which reads pressure, tilt and the eraser
//   end from GTK because WebKitGTK drops them, and streams batches over a Tauri Channel at least
//   every 8 ms. It wraps the pointer source for touch and for a real mouse.
//
// Times are float64 ms on the `performance.now()` clock. Never store them as float32: after 2.3 h
// of uptime float32 resolves only 1 ms, after a day 8 ms. The helper's monotonic GDK times are
// mapped onto this clock by the ping offset in its source.
//
// This file defines the contract only; the sources live next to it. Only this directory of
// @paigares/ink may import Tauri.

import type { InputCaps } from '@paigares/api';

/** What produced the samples. A pen whose eraser end touches is `eraser`. */
export type SampleKind = 'pen' | 'eraser' | 'touch' | 'mouse';

/**
 * Where in a contact the samples are:
 * - `hover`: the pen is in range but not touching (proximity; touch is ignored meanwhile and for
 *   500 ms after);
 * - `down`: the first sample of a contact, alone in its batch;
 * - `move`: samples while touching;
 * - `up`: the last sample of a contact, alone in its batch; the stroke is kept;
 * - `cancel`: the contact ended without a lift. The system took it away (`pointercancel`, GTK
 *   grab broken, a lost pointer capture), or the source found that its lift was lost (the same
 *   pointer or another pen or mouse went down). A pen's or a mouse's stroke ends at its last
 *   sample and is kept: ink is never thrown away because a contact ended oddly. A finger's
 *   stroke is dropped, because the system's palm rejection and its gestures arrive this way.
 *   The batch carries the last known position; it is not a sample of the stroke;
 * - `leave`: a hovering pen left range. Never ends a contact: a pen that is down ends with `up`
 *   or `cancel`.
 */
export type SamplePhase = 'down' | 'move' | 'up' | 'cancel' | 'hover' | 'leave';

/** Values per sample in {@link SampleBatch.samples}. */
export const SAMPLE_STRIDE = 8;

/** Offsets of the values of one sample. */
export const SampleField = {
  /** x in CSS px relative to the viewport (like `clientX`). */
  x: 0,
  /** y in CSS px relative to the viewport (like `clientY`). */
  y: 1,
  /** Pressure 0 to 1; NaN when the source has none (see {@link SampleBatch.pressure}). */
  pressure: 2,
  /** Tilt towards +x in degrees, -90 to 90; NaN when absent. */
  tiltX: 3,
  /** Tilt towards +y in degrees, -90 to 90; NaN when absent. */
  tiltY: 4,
  /** Time in ms on the `performance.now()` clock. */
  time: 5,
  /**
   * Contact width in CSS px (like `PointerEvent.width`); NaN when the source reports no size
   * (see {@link SampleBatch.contactSize}). Palm rejection never lets a contact over 35 px write.
   */
  width: 6,
  /** Contact height in CSS px; NaN when absent. */
  height: 7,
} as const;

/** Bits of {@link SampleBatch.buttons}, as in `PointerEvent.buttons`. */
export const Buttons = {
  /** Tip contact, left mouse button, or a touching finger. */
  contact: 1,
  /** The pen's barrel (side) button, or the right mouse button: erases while held. */
  barrel: 2,
  /** The eraser end touches. */
  eraser: 32,
} as const;

/**
 * A run of samples of one pointer with the same kind, phase and buttons. A source flushes a
 * batch when any of those change, and at the latest every 8 ms; nothing is dropped, coalesced
 * samples included.
 */
export interface SampleBatch {
  /** The pointer; stays the same from `down` to `up` or `leave`. */
  pointerId: number;
  kind: SampleKind;
  phase: SamplePhase;
  /** {@link Buttons} bits held for every sample of the batch. */
  buttons: number;
  /** The samples carry pressure (otherwise the pressure values are NaN). */
  pressure: boolean;
  /** The samples carry tilt (otherwise the tilt values are NaN). */
  tilt: boolean;
  /**
   * The samples carry a real contact size (otherwise width and height are NaN). Pointer Events
   * report 1 × 1 for devices without one; a source turns that into NaN. Without contact size the
   * engine falls back to proximity-only palm rejection.
   */
  contactSize: boolean;
  /** {@link SAMPLE_STRIDE} float64 values per sample, in {@link SampleField} order. */
  samples: Float64Array;
  /**
   * At most one frame of predicted samples, same layout; drawn on the live layer, never stored.
   * Only in `move` batches.
   */
  predicted?: Float64Array;
}

/** One sample, unpacked; for tests and slow paths (the engine reads the arrays directly). */
export interface Sample {
  x: number;
  y: number;
  /** 0 to 1, absent when the source has no pressure. */
  pressure?: number;
  tiltX?: number;
  tiltY?: number;
  /** Contact size in CSS px, absent when the source has none. */
  width?: number;
  height?: number;
  /** ms on the `performance.now()` clock, float64. */
  time: number;
}

/** The number of samples in a batch. */
export function sampleCount(batch: SampleBatch): number {
  return batch.samples.length / SAMPLE_STRIDE;
}

/** Sample `i` of a batch, unpacked. */
export function sampleAt(batch: SampleBatch, i: number): Sample {
  const s = batch.samples;
  const o = i * SAMPLE_STRIDE;
  const v = (f: number) => s[o + f] ?? Number.NaN;
  const out: Sample = { x: v(SampleField.x), y: v(SampleField.y), time: v(SampleField.time) };
  const p = v(SampleField.pressure);
  if (!Number.isNaN(p)) out.pressure = p;
  const tx = v(SampleField.tiltX);
  const ty = v(SampleField.tiltY);
  if (!Number.isNaN(tx) && !Number.isNaN(ty)) {
    out.tiltX = tx;
    out.tiltY = ty;
  }
  const w = v(SampleField.width);
  const h = v(SampleField.height);
  if (!Number.isNaN(w) && !Number.isNaN(h)) {
    out.width = w;
    out.height = h;
  }
  return out;
}

/** Packs samples into the layout of {@link SampleBatch.samples}. */
export function packSamples(samples: readonly Sample[]): Float64Array {
  const out = new Float64Array(samples.length * SAMPLE_STRIDE);
  samples.forEach((s, i) => {
    const o = i * SAMPLE_STRIDE;
    out[o + SampleField.x] = s.x;
    out[o + SampleField.y] = s.y;
    out[o + SampleField.pressure] = s.pressure ?? Number.NaN;
    out[o + SampleField.tiltX] = s.tiltX ?? Number.NaN;
    out[o + SampleField.tiltY] = s.tiltY ?? Number.NaN;
    out[o + SampleField.time] = s.time;
    out[o + SampleField.width] = s.width ?? Number.NaN;
    out[o + SampleField.height] = s.height ?? Number.NaN;
  });
  return out;
}

/** Receives what a source delivers. Called synchronously from the source's event handlers. */
export interface InputSink {
  /** A batch of samples. While the pen is down the engine neither calls the core nor the DOM. */
  batch(batch: SampleBatch): void;
  /** The source learned more about the hardware (for example the first pen seen). */
  caps?(caps: InputCaps): void;
  /**
   * Fingers that scrolled with the trackpad lifted at `time` (page clock), where the platform
   * tells and does not roll the page out by itself.
   */
  scrollEnd?(time: number): void;
}

/** A platform's pen, touch and mouse input. */
export interface InputSource {
  /** `pointer` for DOM Pointer Events, `gtk` for the Linux pen helper (with pointer fallback). */
  readonly kind: 'pointer' | 'gtk';
  /** What this source has seen of the hardware so far. */
  readonly caps: InputCaps;
  /**
   * Starts delivering input that hits `target` (and pen hover anywhere over the window) to
   * `sink`; the returned function stops it and releases every listener and channel.
   */
  attach(target: HTMLElement, sink: InputSink): () => void;
}
