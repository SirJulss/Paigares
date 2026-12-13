import { describe, expect, it } from 'vitest';
import { IdGenerator } from './id';
import { encodeSyntheticStroke, strokeBounds } from './stroke';
import {
  BATCH_HEADER_LEN,
  FRAME_ARGS_MAX,
  FRAME_MAX,
  decodeCallFrame,
  decodeInkBatch,
  decodeInkRequest,
  encodeCallFrame,
  encodeInkBatch,
  isValidMatrix,
  penColourCode,
  penColourFromCode,
  WireError,
  type InkBatch,
} from './wire';

/** The value, or a failed test when it is missing. */
function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error('missing value');
  return value;
}

const ids = new IdGenerator();
const page = ids.next(1_765_584_000_000);
const stroke = encodeSyntheticStroke({
  tool: 'fountain',
  colour: 1,
  width: 240,
  t0: 1_765_584_000_000,
  dur: 300,
  points: [
    [10, 20],
    [30.5, 25],
    [12, 80],
  ],
});

function sample(): InkBatch {
  return {
    page,
    rev: 7,
    records: [
      { id: ids.next(), stroke },
      {
        id: ids.next(),
        stroke,
        xf: [2, 0, 0, 2, 10, -5.5],
        style: { colour: { code: 18 }, width: 300 },
        author: ids.next(),
      },
      { id: ids.next(), stroke, style: { colour: { code: 255, r: 1, g: 2, b: 3, tone: 1 } } },
    ],
  };
}

function kind(bytes: Uint8Array): string {
  try {
    decodeInkBatch(bytes);
    return 'ok';
  } catch (e) {
    return e instanceof WireError ? e.kind : String(e);
  }
}

describe('ink batch', () => {
  it('round-trips', () => {
    const b = sample();
    expect(decodeInkBatch(encodeInkBatch(b))).toEqual(b);
    expect(encodeInkBatch({ page, rev: 0, records: [] }).length).toBe(BATCH_HEADER_LEN);
  });

  // Review finding core-2 of 13 December 2026: the answer of `ink.page` holds every stroke of
  // its page, however many; only a request is limited to 10,000 records.
  it('reads an answer with more records than a request may carry', () => {
    const records = Array.from({ length: 10_001 }, () => ({ id: ids.next(), stroke }));
    const answer = encodeInkBatch({ page, rev: 3, records });
    expect(decodeInkBatch(answer).records).toEqual(records);
    expect(() => decodeInkRequest(answer)).toThrow(WireError);
    const most = encodeInkBatch({ page, rev: 0, records: records.slice(1) });
    expect(decodeInkRequest(most).records).toHaveLength(10_000);
  });

  it('rejects what the Rust decoder rejects', () => {
    const good = encodeInkBatch(sample());
    expect(kind(good.slice(0, -1))).toBe('truncated');
    expect(kind(Uint8Array.from([...good, 0]))).toBe('trailing');
    const bad = (at: number, value: number) => {
      const b = good.slice();
      b[at] = value;
      return kind(b);
    };
    expect(bad(0, 88)).toBe('magic');
    expect(bad(4, 2)).toBe('version');
    expect(bad(5, 1)).toBe('reserved');
    expect(bad(BATCH_HEADER_LEN + 16, 0x80)).toBe('reserved');

    const dup = sample();
    dup.records[1] = { ...must(dup.records[1]), id: must(dup.records[0]).id };
    expect(kind(encodeInkBatch(dup))).toBe('duplicate_id');
    const flat = sample();
    flat.records[1] = { ...must(flat.records[1]), xf: [1, 1, 1, 1, 0, 0] };
    expect(kind(encodeInkBatch(flat))).toBe('transform');
    const nan = sample();
    nan.records[1] = { ...must(nan.records[1]), xf: [Number.NaN, 0, 0, 1, 0, 0] };
    expect(kind(encodeInkBatch(nan))).toBe('transform');
    const empty = sample();
    empty.records[0] = { ...must(empty.records[0]), stroke: new Uint8Array(0) };
    expect(kind(encodeInkBatch(empty))).toBe('empty_stroke');
    const w0 = sample();
    w0.records[1] = { ...must(w0.records[1]), style: { width: 0 } };
    expect(kind(encodeInkBatch(w0))).toBe('style');
    const unknownColour = sample();
    unknownColour.records[1] = {
      ...must(unknownColour.records[1]),
      style: { colour: { code: 9 } },
    };
    expect(kind(encodeInkBatch(unknownColour))).toBe('style');

    const many = encodeInkBatch({ page, rev: 0, records: [] });
    new DataView(many.buffer).setUint32(32, 10_001, true);
    expect(() => decodeInkRequest(many)).toThrow('too_many');
  });

  it('never throws anything but WireError on random bytes', () => {
    let seed = 1;
    const rnd = () => (seed = (seed * 1_103_515_245 + 12_345) % 2 ** 31) % 256;
    const good = encodeInkBatch(sample());
    for (let i = 0; i < 2000; i++) {
      const b = good.slice();
      for (let j = 0; j < 3; j++) b[rnd() % b.length] = rnd();
      const k = kind(b.slice(0, rnd() % 2 ? b.length : rnd() % b.length));
      expect(k === 'ok' || !k.startsWith('Error')).toBe(true);
    }
  });
});

describe('call frame', () => {
  it('round-trip', () => {
    const payload = encodeInkBatch(sample());
    const frame = { name: 'ink.add', args: '{"session":"x","title":"Übung ä"}', payload };
    const bytes = encodeCallFrame(frame);
    expect(decodeCallFrame(bytes)).toEqual(frame);
    // Sizes are checked before anything is read, as in the core (crates/model/src/wire.rs).
    const wide = ' '.repeat(FRAME_ARGS_MAX + 1);
    expect(() => decodeCallFrame(encodeCallFrame({ ...frame, args: wide }))).toThrow(/too_large/);
    expect(decodeCallFrame(encodeCallFrame({ ...frame, args: wide.slice(1) })).args).toHaveLength(
      FRAME_ARGS_MAX,
    );
    expect(() => decodeCallFrame(new Uint8Array(FRAME_MAX + 1))).toThrow(/too_large/);
    expect(FRAME_MAX).toBe(4 + 2 + 64 + 4 + 1024 * 1024 + 4 * 1024 * 1024);
    expect(() => decodeCallFrame(encodeCallFrame({ ...frame, name: 'Ink.Add' }))).toThrow(
      WireError,
    );
  });
});

describe('colours, matrices, strokes', () => {
  it('maps pen colours to stroke colour bytes', () => {
    expect(penColourCode({ ink: 'ink' })).toBe(0);
    expect(penColourCode({ ink: 'grey' })).toBe(7);
    expect(penColourCode({ highlighter: 'yellow' })).toBe(16);
    expect(penColourCode({ highlighter: 'orange' })).toBe(20);
    for (let code = 0; code < 32; code++) {
      const c = penColourFromCode(code);
      if (c) expect(penColourCode(c)).toBe(code);
    }
    expect(penColourFromCode(8)).toBeUndefined();
    expect(penColourFromCode(255)).toBeUndefined();
  });

  it('checks matrices like the core', () => {
    expect(isValidMatrix([1, 0, 0, 1, 0, 0])).toBe(true);
    expect(isValidMatrix([0, 0, 0, 0, 0, 0])).toBe(false);
    expect(isValidMatrix([1, 0, 0, 1, 2e6, 0])).toBe(false);
    expect(isValidMatrix([Infinity, 0, 0, 1, 0, 0])).toBe(false);
  });

  it('reads stroke bounds, also transformed', () => {
    expect(strokeBounds(stroke)).toEqual({ x: 10, y: 20, w: 20.5, h: 60 });
    expect(strokeBounds(stroke, [2, 0, 0, 2, 100, 0])).toEqual({ x: 120, y: 40, w: 41, h: 120 });
    expect(strokeBounds(new Uint8Array([2, 0]))).toBeUndefined();
    expect(strokeBounds(stroke.slice(0, 9))).toBeUndefined();
  });
});
