import type { Block } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import {
  anchorOf,
  blockInView,
  blocksOfStrokes,
  changedKeys,
  checkList,
  contentPieces,
  editableSource,
  flowsOn,
  paragraphsOf,
  showsInk,
  sourceOf,
  toCheck,
} from './typeset';

function block(over: Partial<Block> & { key: string }): Block {
  return {
    page: 'p1',
    page_number: 1,
    block_type: 'math',
    bbox: { x: 0, y: 0, w: 100, h: 40 },
    strokes: ['s1'],
    region: 'r',
    status: 'read',
    content: { kind: 'math', tex: 'x', display: true },
    tok_conf: [99],
    uncertain: [],
    alts: [],
    ...over,
  };
}

describe('the check list', () => {
  it('holds uncertain, unparsable and stale readings, lowest confidence first', () => {
    const blocks = [
      block({ key: 'a', status: 'read' }),
      block({ key: 'b', status: 'uncertain', tok_conf: [99, 58] }),
      block({ key: 'c', status: 'uncertain', tok_conf: [41] }),
      block({ key: 'd', status: 'parse_error', tok_conf: [96] }),
      block({ key: 'e', status: 'stale', tok_conf: [] }),
      block({ key: 'f', status: 'uncertain', tok_conf: [58] }),
      block({ key: 'g', status: 'confirmed' }),
    ];
    expect(blocks.filter(toCheck).map((b) => b.key)).toEqual(['b', 'c', 'd', 'e', 'f']);
    expect(checkList(blocks).map((b) => b.key)).toEqual(['d', 'e', 'c', 'b', 'f']);
  });
});

describe('lines of one paragraph', () => {
  const line = (key: string, over: Partial<Block> = {}) =>
    block({
      key,
      block_type: 'paragraph',
      content: { kind: 'text', inlines: [{ kind: 'text', text: key }] },
      ...over,
    });
  const next = (key: string, over: Partial<Block> = {}) => line(key, { continues: true, ...over });
  const keys = (blocks: Block[]) => paragraphsOf(blocks).map((p) => p.map((b) => b.key).join());

  it('a line that continues joins the paragraph before it, read or confirmed', () => {
    expect(keys([line('a'), next('b'), next('c', { status: 'confirmed' }), line('d')])).toEqual([
      'a,b,c',
      'd',
    ]);
  });

  it('a line that is still ink or to check keeps its place between the text', () => {
    // As `flows_on` of the exports: only two lines that both export as typeset are one paragraph.
    for (const status of ['unread', 'reading', 'uncertain', 'stale', 'parse_error'] as const) {
      expect(keys([line('a'), next('b', { status }), next('c')]), status).toEqual(['a', 'b', 'c']);
    }
    expect(keys([line('a'), next('b', { content: { kind: 'ink' } }), next('c')])).toEqual([
      'a',
      'b',
      'c',
    ]);
  });

  it('nothing joins a formula, or a line of another page', () => {
    expect(flowsOn(block({ key: 'f' }), next('b'))).toBe(false);
    expect(flowsOn(line('a'), next('b', { page: 'p2' }))).toBe(false);
    expect(flowsOn(line('a'), line('b'))).toBe(false);
  });
});

describe('the source of a block', () => {
  it('is the LaTeX of a formula and text with $…$ around inline formulas', () => {
    expect(sourceOf({ kind: 'math', tex: '\\delta', display: true })).toBe('\\delta');
    expect(
      sourceOf({
        kind: 'text',
        inlines: [
          { kind: 'text', text: 'Ein DEA ist ' },
          { kind: 'math', tex: 'M' },
          { kind: 'text', text: '.' },
        ],
      }),
    ).toBe('Ein DEA ist $M$.');
    expect(sourceOf({ kind: 'ink' })).toBe('');
  });

  it('edits a block shown as ink from its best alternative', () => {
    expect(
      editableSource(
        block({ key: 'a', content: { kind: 'ink' }, alts: [{ text: 'y', conf: 30 }] }),
      ),
    ).toBe('y');
    expect(
      editableSource(
        block({
          key: 'a',
          status: 'parse_error',
          content: { kind: 'math', tex: '\\frac{1}{', display: true },
        }),
      ),
    ).toBe('\\frac{1}{');
  });

  it('shows unread, reading, unparsable and unreadable blocks as ink', () => {
    for (const status of ['unread', 'reading', 'parse_error', 'unreadable'] as const) {
      expect(showsInk(block({ key: 'a', status })), status).toBe(true);
    }
    expect(showsInk(block({ key: 'a', status: 'uncertain' }))).toBe(false);
    expect(anchorOf(block({ key: 'a', strokes: ['s3', 's7'] }))).toBe('s3');
  });
});

describe('linking the page and the panel', () => {
  const blocks = [
    block({ key: 'a', strokes: ['s1', 's2'], bbox: { x: 0, y: 10, w: 100, h: 40 } }),
    block({ key: 'b', strokes: ['s3'], bbox: { x: 0, y: 80, w: 100, h: 40 } }),
    block({ key: 'c', page: 'p2', strokes: ['s4'], bbox: { x: 0, y: 10, w: 100, h: 40 } }),
  ];

  it('finds the blocks a lasso selection touches', () => {
    expect([...blocksOfStrokes(blocks, 'p1', ['s2', 's3'])]).toEqual(['a', 'b']);
    expect([...blocksOfStrokes(blocks, 'p2', ['s2'])]).toEqual([]);
  });

  it('finds the block of the page part in view', () => {
    expect(blockInView(blocks, 'p1', 0)?.key).toBe('a');
    expect(blockInView(blocks, 'p1', 60)?.key).toBe('b');
    expect(blockInView(blocks, 'p1', 500)?.key).toBe('b');
    expect(blockInView(blocks, 'p3', 0)).toBeUndefined();
  });

  it('names the blocks a reload changed', () => {
    const next = [blocks[0], { ...blocks[1], status: 'confirmed' as const }, blocks[2]] as Block[];
    expect(changedKeys(blocks, next)).toEqual(['b']);
  });
});

describe('the pieces of a block', () => {
  it('keep a dollar sign and a backslash in plain text as text', () => {
    // Review of #63: "kostet 5$ pro Monat" was parsed again from its source and drew nothing.
    expect(
      contentPieces(
        { kind: 'text', inlines: [{ kind: 'text', text: 'kostet 5$ pro \\Monat' }] },
        [],
      ),
    ).toEqual([{ math: false, text: 'kostet 5$ pro \\Monat', spans: [] }]);
  });

  it('move the uncertain spans of the source into each piece', () => {
    // Source: "Ein $M$ mit Q" — the formula M starts at 5, " mit Q" at 7.
    const content = {
      kind: 'text' as const,
      inlines: [
        { kind: 'text' as const, text: 'Ein ' },
        { kind: 'math' as const, tex: 'M' },
        { kind: 'text' as const, text: ' mit Q' },
      ],
    };
    expect(contentPieces(content, [{ start: 2, end: 8 }])).toEqual([
      { math: false, text: 'Ein ', spans: [{ start: 2, end: 4 }] },
      { math: true, text: 'M', spans: [{ start: 0, end: 1 }] },
      { math: false, text: ' mit Q', spans: [{ start: 0, end: 1 }] },
    ]);
    expect(
      contentPieces({ kind: 'math', tex: '\\delta(q, 3)', display: true }, [
        { start: 10, end: 11 },
      ]),
    ).toEqual([{ math: true, text: '\\delta(q, 3)', spans: [{ start: 10, end: 11 }] }]);
  });
});
