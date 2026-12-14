import { describe, expect, it } from 'vitest';
import type { InkRecord } from '@paigares/api';
import { opStrokes } from './ops';
import type { InkOp } from './types';

const record = (id: string): InkRecord => ({ id, stroke: new Uint8Array([1]) });
const IDENTITY: [number, number, number, number, number, number] = [1, 0, 0, 1, 0, 0];

describe('opStrokes', () => {
  it('names the strokes an operation adds, removes or changes on a page', () => {
    const add: InkOp = { type: 'add', page: 'p1', records: [record('a'), record('b')] };
    expect(opStrokes(add, 'p1')).toEqual(['a', 'b']);
    expect(opStrokes(add, 'p2')).toEqual([]);

    const erase: InkOp = {
      type: 'erase',
      page: 'p1',
      remove: ['a'],
      pieces: [record('a1'), record('a2')],
      parents: ['a', 'a'],
    };
    expect(opStrokes(erase, 'p1')).toEqual(['a', 'a1', 'a2']);
    expect(opStrokes(erase, 'p2')).toEqual([]);

    const transform: InkOp = { type: 'transform', page: 'p1', ids: ['a'], matrix: IDENTITY };
    expect(opStrokes(transform, 'p1')).toEqual(['a']);
    const restyle: InkOp = { type: 'restyle', page: 'p1', ids: ['b'], colour: { ink: 'red' } };
    expect(opStrokes(restyle, 'p1')).toEqual(['b']);
    expect(opStrokes(restyle, 'p2')).toEqual([]);
  });

  it('counts a move on both of its pages', () => {
    const move: InkOp = { type: 'move', from: 'p1', to: 'p2', ids: ['a', 'b'], matrix: IDENTITY };
    expect(opStrokes(move, 'p1')).toEqual(['a', 'b']);
    expect(opStrokes(move, 'p2')).toEqual(['a', 'b']);
    expect(opStrokes(move, 'p3')).toEqual([]);
  });
});
