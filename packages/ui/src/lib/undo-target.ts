// Where an undo or redo takes the view (docs/api/test1.md §6.6). One case needs more than the
// answer's `location`: the stroke that made a page was undone, so the page is gone again. The
// core then names the last page of the lecture, and the empty page the editor shows after it
// stands for the page that went.

import type { Location, UndoResult } from '@paigares/api';

/** A page to show, and whether it only stands next to the page the step was on. */
export type PageTarget = Extract<Location, { at: 'page' }> & {
  /** The step's own page is gone; the empty page after `page` stands for it. */
  gone?: true;
};

/**
 * The page an undo or redo answer leads to, or undefined when it leads to the library or a
 * course. `gone` is set when the answer's ink is all on pages other than the one it names: the
 * strokes went together with their page.
 */
export function pageTarget(result: UndoResult): PageTarget | undefined {
  const at = result.location;
  if (!at || at.at !== 'page') return undefined;
  const gone = result.ink.length > 0 && !result.ink.some((delta) => delta.page === at.page);
  return gone ? { ...at, gone: true } : at;
}
