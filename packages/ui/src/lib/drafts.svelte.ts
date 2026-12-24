// What the person typed into "LaTeX bearbeiten" and has not saved: one draft per block, named by
// its page and smallest stroke (`idOf` in lib/typeset.ts). The drafts live here, outside the
// panel, so nothing that happens to the panel loses typed text: the line may join its paragraph
// when a neighbour is confirmed, another block may be opened, the panel may close and the lecture
// may be left (review of 23 December 2026). Only Übernehmen and Abbrechen end a draft. They stay in
// this window and are gone when it closes.

import type { Block, DocId, StrokeId } from '@paigares/api';
import type { SourceSpan } from '@paigares/preview';
import { SvelteMap } from 'svelte/reactivity';
import { blockOf, editableSource, idOf } from './typeset';

export class Draft {
  text: string = $state('');
  /** What the field says under it: why the source cannot be set, or why it was not saved. */
  error: string | undefined = $state();
  /** The source the field opened with: a draft that still holds it is no change. */
  readonly base: string;
  readonly page: DocId;
  /** The handwriting it belongs to, to find its block again when the lines are cut anew. */
  strokes: readonly StrokeId[];
  /** Where the caret was, for a field that is drawn anew. */
  caret: number | undefined;
  /** The place that was tapped: selected once, when the field opens. */
  spot: SourceSpan | undefined;

  constructor(block: Block) {
    this.base = editableSource(block);
    this.text = this.base;
    this.page = block.page;
    this.strokes = block.strokes;
  }

  /** Whether text would be lost without it. */
  get changed(): boolean {
    return this.text !== this.base;
  }
}

class Drafts {
  readonly #all = new SvelteMap<string, Draft>();

  /** The draft of the block named `id`. */
  of(id: string): Draft | undefined {
    return this.#all.get(id);
  }

  /** Whether the block has text that would be lost without its draft. */
  changed(id: string): boolean {
    return this.#all.get(id)?.changed === true;
  }

  /**
   * Opens the field of a block: with the draft it has, else with its source and `spot`, the place
   * in it that was tapped, selected.
   */
  open(block: Block, spot?: SourceSpan): void {
    if (this.#all.has(idOf(block))) return;
    const draft = new Draft(block);
    draft.spot = spot;
    this.#all.set(idOf(block), draft);
  }

  drop(id: string): void {
    this.#all.delete(id);
  }

  /** The field closes without an answer: only text that was typed stays. */
  leave(id: string): void {
    if (!this.changed(id)) this.drop(id);
  }

  /** The document was read again: a draft follows its handwriting into the block that has it now. */
  follow(blocks: readonly Block[]): void {
    const names = new Set(blocks.map(idOf));
    for (const [id, draft] of [...this.#all]) {
      if (names.has(id)) continue;
      const now = blockOf(blocks, draft.page, draft.strokes);
      if (!now || this.#all.has(idOf(now))) continue;
      draft.strokes = now.strokes;
      this.#all.set(idOf(now), draft);
      this.#all.delete(id);
    }
  }
}

export const drafts = new Drafts();
