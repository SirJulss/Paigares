import type { Block } from '@paigares/api';
import { afterEach, describe, expect, it } from 'vitest';
import { drafts } from './drafts.svelte';
import { idOf } from './typeset';

function block(key: string, strokes: string[], text = 'read'): Block {
  return {
    key,
    page: 'p1',
    page_number: 1,
    block_type: 'paragraph',
    bbox: { x: 0, y: 0, w: 100, h: 40 },
    strokes,
    region: 'r',
    status: 'read',
    content: { kind: 'text', inlines: [{ kind: 'text', text }] },
    tok_conf: [],
    uncertain: [],
    alts: [],
  };
}

function typed(b: Block, text: string) {
  drafts.open(b);
  const draft = drafts.of(idOf(b));
  if (!draft) throw new Error('the draft is open');
  draft.text = text;
  return draft;
}

afterEach(() => {
  for (const id of ['p1/1', 'p1/2', 'p1/3']) drafts.drop(id);
});

describe('drafts', () => {
  it('start with the source and keep what was typed when the field opens again', () => {
    const b = block('a', ['1']);
    drafts.open(b);
    expect(drafts.of('p1/1')?.text).toBe('read');
    typed(b, 'typed');
    drafts.open(b);
    expect(drafts.of('p1/1')?.text).toBe('typed');
  });

  it('go with the field when nothing was typed, and stay otherwise', () => {
    drafts.open(block('a', ['1']));
    drafts.leave('p1/1');
    expect(drafts.of('p1/1')).toBeUndefined();
    typed(block('b', ['2']), 'typed');
    drafts.leave('p1/2');
    expect(drafts.changed('p1/2')).toBe(true);
    drafts.drop('p1/2');
    expect(drafts.of('p1/2')).toBeUndefined();
  });

  it('follow the handwriting into the block that has it now', () => {
    typed(block('a', ['2', '4']), 'typed');
    // The line grew together with the one before it, whose first stroke is smaller.
    drafts.follow([block('c', ['1', '2', '4'])]);
    expect(drafts.of('p1/2')).toBeUndefined();
    expect(drafts.of('p1/1')?.text).toBe('typed');
  });

  it('never take the place of another draft, and wait while their block is gone', () => {
    typed(block('a', ['1']), 'first');
    typed(block('b', ['2']), 'second');
    drafts.follow([block('c', ['1', '2'])]);
    expect(drafts.of('p1/1')?.text).toBe('first');
    expect(drafts.of('p1/2')?.text).toBe('second');
    drafts.follow([]);
    expect(drafts.of('p1/1')?.text).toBe('first');
  });
});
