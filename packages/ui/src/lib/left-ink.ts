// What an editor leaves to the next one of the same lecture while its save queue still holds
// operations (a save that fails is tried again; a disk can be slow). The core does not have
// these strokes, so an editor that opens now would read the page without them while the notice
// says that the ink stays visible (#18). It puts them on the page itself, as the person saw
// them last, and its queue goes on behind the one that was left (`SaverHost.behind`).

import type { DocId, InkRecord } from '@paigares/api';
import type { InkSaver } from './ink-saver';

export interface LeftInk {
  saver: InkSaver;
  /** Per page the strokes the waiting operations touched. One that is missing was erased. */
  ink: ReadonlyMap<DocId, readonly InkRecord[]>;
  /** The empty page after the last one, when a stroke waits on it: that stroke makes the page. */
  extraPage: DocId | undefined;
}

/** By lecture. */
const left = new Map<DocId, LeftInk>();

/** What an editor of the lecture `section` left, until its save queue is empty. */
export function leftInk(section: DocId): LeftInk | undefined {
  return left.get(section);
}

/** Leaves `ink` to the next editor of the lecture `section`, in place of what was left before. */
export function leaveInk(section: DocId, ink: LeftInk): void {
  left.set(section, ink);
  void ink.saver.settled().then(() => {
    if (left.get(section) === ink) left.delete(section);
  });
}
