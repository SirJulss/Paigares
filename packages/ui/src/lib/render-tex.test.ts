import type { Block } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import { offeredAlts } from './render-tex';

function block(blockType: Block['block_type'], alts: string[]): Block {
  return {
    key: 'k',
    page: 'p1',
    page_number: 1,
    block_type: blockType,
    bbox: { x: 0, y: 0, w: 100, h: 40 },
    strokes: ['s1'],
    region: 'r',
    status: 'confirmed',
    content: { kind: 'ink' },
    tok_conf: [],
    uncertain: [],
    alts: alts.map((text, i) => ({ text, conf: 90 - i })),
  };
}
const texts = (b: Block) => offeredAlts(b).map((a) => a.text);

describe('the alternatives a block offers', () => {
  it('leaves out what KaTeX rejects: a tap would save it', () => {
    // Seen in the real app: the rejected reading of a corrected block was an empty chip.
    expect(texts(block('math', ['\\frac{a', '\\frac{a}{b}', '']))).toEqual(['\\frac{a}{b}']);
    expect(texts(block('paragraph', ['$\\frac{a$', 'a $x$', 'costs $5']))).toEqual(['a $x$']);
  });

  it('offers a formula that stands only on its own line, and code as it is', () => {
    expect(texts(block('math', ['a = b \\tag{1}']))).toEqual(['a = b \\tag{1}']);
    expect(texts(block('code', ['echo $f', '  ']))).toEqual(['echo $f']);
  });

  it('offers three at most, best first', () => {
    expect(texts(block('math', ['a', 'b', 'c', 'd']))).toEqual(['a', 'b', 'c']);
  });
});
