// From the records of an ink batch to what the renderer takes (render/protocol.ts, `StrokePut`),
// the way the engine does it for the editor: the transform and the style override of each record,
// and the box around its ink from the core's page index. With the same boxes the renderer skips
// the same strokes (outside the picture, or too small to see) as in the editor.

import type { InkRecord } from '@paigares/api';
import type { StrokePut } from '../render/protocol';
import { InkCoreError, type InkCore } from '../wasm/core';

/**
 * The page handle the boxes are computed under in the core's index. The painter's core is its
 * own instance, so the handle collides with nothing; the page is dropped again before this
 * returns.
 */
const SCRATCH_PAGE = 1;

/**
 * The strokes of `records` for the renderer, in batch order (the order the editor paints them
 * in). A stroke this build cannot decode is left out, as in the editor.
 */
export function strokesOf(core: InkCore, records: readonly InkRecord[]): StrokePut[] {
  const put: StrokePut[] = [];
  try {
    let handle = 0;
    for (const record of records) {
      handle += 1;
      let bounds;
      try {
        bounds = core.scenePut(
          SCRATCH_PAGE,
          handle,
          record.stroke,
          record.xf,
          record.style?.width,
        );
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
    }
  } finally {
    core.sceneDrop(SCRATCH_PAGE);
  }
  return put;
}
