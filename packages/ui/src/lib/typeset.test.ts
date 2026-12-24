import type { Block } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import {
  anchorOf,
  blockInView,
  blockOf,
  blocksOfStrokes,
  checkEntries,
  checkList,
  choicesOf,
  confirmable,
  contentPieces,
  correctable,
  editableSource,
  flowsOn,
  heldEntries,
  idOf,
  paragraphsOf,
  showsInk,
  sourceKind,
  sourceOf,
  toCheck,
  typable,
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

describe('the entries of the check list', () => {
  const math = (tex: string) => ({ kind: 'math' as const, tex, display: true });
  const open = (key: string, tex: string, over: Partial<Block> = {}) =>
    block({ key, strokes: [key], status: 'uncertain', content: math(tex), ...over });
  const keys = (entries: Block[][]) => entries.map((e) => e.map((b) => b.key).join());

  it('are one for identical readings, at the place of the first', () => {
    expect(
      keys(checkEntries([open('a', 'x'), open('b', 'y'), open('c', 'x'), open('d', 'x')])),
    ).toEqual(['a,c,d', 'b']);
  });

  it('keep apart what is not the same thing to decide', () => {
    expect(
      keys(
        checkEntries([
          open('a', 'x'),
          open('b', 'x', { block_type: 'matrix' }),
          // Shown as handwriting: two rejected readings are two things to look at.
          open('c', 'x', { status: 'parse_error' }),
          open('d', 'x', { status: 'parse_error' }),
          // The ink changed under a correction: each one is its own question.
          open('e', 'x', { status: 'stale' }),
          open('f', 'x', { status: 'stale' }),
        ]),
      ),
    ).toEqual(['a', 'b', 'c', 'd', 'e', 'f']);
  });

  it('stay where they are once decided, and new ones come last', () => {
    const first = [open('a', 'x'), open('b', 'y'), open('c', 'x')];
    const held = checkEntries(first).map((e) => e.map(idOf));
    const decided = first.map((b) =>
      b.key === 'b' ? b : { ...b, status: 'confirmed' as const, content: math('z') },
    );
    expect(keys(heldEntries(held, [...decided, open('d', 'w')]))).toEqual(['a,c', 'b', 'd']);
    // One of the two went another way: they are no longer one entry.
    const apart = [decided[0], first[1], first[2]] as Block[];
    expect(keys(heldEntries(held, apart))).toEqual(['a', 'c', 'b']);
    // A block that is gone leaves its entry.
    expect(keys(heldEntries(held, [decided[2], first[1]] as Block[]))).toEqual(['c', 'b']);
  });
});

describe('the other readings of a block', () => {
  it('are the alternatives until one is chosen', () => {
    expect(choicesOf(['a', 'b'], 'x', undefined)).toEqual(['a', 'b']);
  });

  it('never hold the reading that is shown (second rating of 23 December 2026)', () => {
    expect(choicesOf(['a', ' x '], 'x', undefined)).toEqual(['a']);
    expect(choicesOf(['x'], 'x', undefined)).toEqual([]);
  });

  it('keep their order after a choice; the replaced reading comes last', () => {
    // The core puts the replaced reading first (review of 23 December 2026, finding 1).
    expect(choicesOf(['x', 'b', 'c'], 'a', ['a', 'b', 'c'])).toEqual(['b', 'c', 'x']);
    // And after a second choice.
    expect(choicesOf(['a', 'c', 'x'], 'b', ['b', 'c', 'x'])).toEqual(['c', 'x', 'a']);
  });
});

describe('what may be done with a block', () => {
  it('corrects what is read, and only says what a drawing is', () => {
    const drawing = block({ key: 'a', block_type: 'sketch', content: { kind: 'ink' } });
    expect([typable(drawing), correctable(drawing)]).toEqual([true, false]);
    expect(correctable(block({ key: 'b', block_type: 'rule' }))).toBe(false);
    expect(correctable(block({ key: 'c' }))).toBe(true);
    const slide = block({
      key: 'd',
      strokes: [],
      content: { kind: 'slide', background: {} as never },
    });
    expect([typable(slide), correctable(slide)]).toEqual([false, false]);
  });

  it('asks whether a shown reading is right, never about handwriting', () => {
    expect(confirmable(block({ key: 'a', status: 'uncertain' }))).toBe(true);
    expect(confirmable(block({ key: 'b', status: 'stale' }))).toBe(true);
    expect(confirmable(block({ key: 'c', status: 'stale', content: { kind: 'ink' } }))).toBe(false);
    expect(confirmable(block({ key: 'd', status: 'parse_error' }))).toBe(false);
    expect(confirmable(block({ key: 'e', status: 'read' }))).toBe(false);
  });

  it('writes formulas, text and code each in its own way', () => {
    expect((['math', 'matrix', 'paragraph', 'code'] as const).map(sourceKind)).toEqual([
      'math',
      'math',
      'text',
      'code',
    ]);
  });

  it('finds the block that holds its handwriting now', () => {
    const blocks = [
      block({ key: 'a', strokes: ['1', '2'] }),
      block({ key: 'b', strokes: ['3'] }),
      block({ key: 'c', page: 'p2', strokes: ['4'] }),
    ];
    expect(blockOf(blocks, 'p1', ['0', '3'])?.key).toBe('b');
    expect(blockOf(blocks, 'p1', ['4'])).toBeUndefined();
    expect(idOf(blocks[0] as Block)).toBe('p1/1');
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
});

describe('the pieces of a block', () => {
  it('keep a dollar sign and a backslash in plain text as text', () => {
    // Review of #63: "kostet 5$ pro Monat" was parsed again from its source and drew nothing.
    expect(
      contentPieces(
        { kind: 'text', inlines: [{ kind: 'text', text: 'kostet 5$ pro \\Monat' }] },
        [],
      ),
    ).toEqual([{ math: false, text: 'kostet 5$ pro \\Monat', spans: [], at: 0 }]);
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
      { math: false, text: 'Ein ', spans: [{ start: 2, end: 4 }], at: 0 },
      { math: true, text: 'M', spans: [{ start: 0, end: 1 }], at: 5 },
      { math: false, text: ' mit Q', spans: [{ start: 0, end: 1 }], at: 7 },
    ]);
    expect(
      contentPieces({ kind: 'math', tex: '\\delta(q, 3)', display: true }, [
        { start: 10, end: 11 },
      ]),
    ).toEqual([{ math: true, text: '\\delta(q, 3)', spans: [{ start: 10, end: 11 }], at: 0 }]);
  });

  it('set a task number apart from the formula it stands before', () => {
    // "2   f(x) = 1" was drawn as "2f(x) = 1", twice f(x).
    const tex = '2 f(x) = 1';
    expect(contentPieces({ kind: 'math', tex, display: true }, [{ start: 0, end: 4 }], 1)).toEqual([
      { math: false, text: '2', spans: [{ start: 0, end: 1 }], at: 0, number: true },
      { math: true, text: 'f(x) = 1', spans: [{ start: 0, end: 2 }], at: 2 },
    ]);
    const line = {
      kind: 'text' as const,
      inlines: [
        { kind: 'math' as const, tex: '13) \\quad w = xyz' },
        { kind: 'math' as const, tex: '|y| > 1' },
      ],
    };
    expect(contentPieces(line, [], 3).map((p) => [p.text, p.at])).toEqual([
      ['13)', 1],
      ['w = xyz', 11],
      ['|y| > 1', 20],
    ]);
  });
});
