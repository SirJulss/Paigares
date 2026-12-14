// From the records of an ink batch to what the renderer takes (render/protocol.ts, `StrokePut`),
// the way the engine does it for the editor: the transform and the style override of each record,
// and the box around its ink from the core's page index. With the same boxes the renderer skips
// the same strokes (outside the picture, or too small to see) as in the editor.

import type { InkRecord } from '@paigares/api';
import type { StrokePut } from '../render/protocol';
import { InkCoreError, type InkCore } from '../wasm/core';

/**
 * Page handles for the core's index while the boxes are computed. The painter's core is its own
 * instance, so they collide with nothing of the editor; each run takes a new one, so two runs
 * that take turns do not meet either. The page is dropped again when the run ends.
 */
let nextScratch = 1;

/**
 * The strokes of `records` for the renderer, in batch order (the order the editor paints them
 * in). A stroke this build cannot decode is left out, as in the editor.
 *
 * A generator, so the main thread can stop between strokes: it yields whenever `pause()` says the
 * slice is over (2,000 strokes take about 10 ms). The list is its return value.
 */
export function* strokesOf(
  core: InkCore,
  records: readonly InkRecord[],
  pause?: () => boolean,
): Generator<void, StrokePut[], void> {
  const scratch = nextScratch;
  nextScratch = nextScratch >= 0x7fff_ffff ? 1 : nextScratch + 1;
  const put: StrokePut[] = [];
  try {
    let handle = 0;
    for (const record of records) {
      handle += 1;
      let bounds;
      try {
        bounds = core.scenePut(scratch, handle, record.stroke, record.xf, record.style?.width);
      } catch (error) {
        if (error instanceof InkCoreError) continue;
        throw error;
      }
      const stroke: StrokePut = { handle, bytes: record.stroke, bounds };
      if (record.xf) stroke.xf = record.xf;
      const colour = record.style?.colour;
      if (colour) {
        stroke.colour = colour.code;
        if ('r' in colour) stroke.custom = [colour.r, colour.g, colour.b, colour.tone];
      }
      if (record.style?.width !== undefined) stroke.width = record.style.width;
      put.push(stroke);
      if (pause?.()) yield;
    }
  } finally {
    core.sceneDrop(scratch);
  }
  return put;
}

/** Runs {@link strokesOf} in one go. */
export function allStrokesOf(core: InkCore, records: readonly InkRecord[]): StrokePut[] {
  const steps = strokesOf(core, records);
  for (;;) {
    const step = steps.next();
    if (step.done) return step.value;
  }
}
