// What an operation of the engine touches. The engine and the editor both need it to know
// which strokes of a page the core cannot have answered for yet.

import type { DocId, StrokeId } from '@paigares/api';
import type { InkOp } from './types';

/**
 * The strokes of `page` that `op` adds, removes or changes. Until the core has answered the
 * operation, an `ink.page` answer may show these strokes as they were before it; pass them to
 * `InkEngine.setPageInk` as `keep` so the page keeps what the person sees.
 */
export function opStrokes(op: InkOp, page: DocId): StrokeId[] {
  switch (op.type) {
    case 'add':
      return op.page === page ? op.records.map((r) => r.id) : [];
    case 'erase':
      return op.page === page ? [...op.remove, ...op.pieces.map((r) => r.id)] : [];
    case 'transform':
    case 'restyle':
      return op.page === page ? [...op.ids] : [];
    case 'move':
      return op.from === page || op.to === page ? [...op.ids] : [];
  }
}

/** The pages an operation changes ink on. */
export function opPages(op: InkOp): DocId[] {
  return op.type === 'move' ? [op.from, op.to] : [op.page];
}
