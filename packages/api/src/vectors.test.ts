// The shared vectors of docs/api/test1-vectors.json; crates/model/tests/vectors.rs checks the
// Rust side against the same file.

import { describe, expect, it } from 'vitest';
import vectors from '../../../docs/api/test1-vectors.json';
import {
  firstPageId,
  IdGenerator,
  idFromBigInt,
  idToBigInt,
  idToBytes,
  idV7,
  idV7UnixMs,
  isId,
} from './id';
import { MockBackend } from './mock';
import { BackendError } from './backend';
import {
  decodeCallFrame,
  decodeInkBatch,
  encodeCallFrame,
  encodeInkBatch,
  type ColourCode,
  type InkRecord,
} from './wire';
import type { Matrix } from './model';
import { encodeSyntheticStroke, strokeBounds } from './stroke';

const unhex = (text: string) =>
  Uint8Array.from(text.match(/../g) ?? [], (b) => Number.parseInt(b, 16));
const hex = (bytes: Uint8Array) => [...bytes].map((b) => b.toString(16).padStart(2, '0')).join('');

describe('ids', () => {
  it('match the known value', () => {
    const { known } = vectors.ids;
    expect(idFromBigInt(BigInt(`0x${known.u128_hex}`))).toBe(known.text);
    expect(idToBigInt(known.text)).toBe(BigInt(`0x${known.u128_hex}`));
  });

  it('build UUIDv7 like the Rust side', () => {
    for (const c of vectors.ids.v7) {
      const id = idV7(c.unix_ms, unhex(c.random_hex));
      expect(id).toBe(c.text);
      expect(hex(idToBytes(id))).toBe(c.bytes_hex);
      expect(idV7UnixMs(id)).toBe(c.unix_ms);
    }
  });

  it('rise in the generator like the Rust side', () => {
    for (const run of vectors.ids.generator) {
      const g = new IdGenerator();
      const got = run.steps.map((s) => g.next(s.unix_ms, unhex(s.random_hex)));
      expect(got).toEqual(run.texts);
    }
  });

  it('derive the first page of a section like the Rust side', () => {
    expect(firstPageId(vectors.first_page.section)).toBe(vectors.first_page.page);
  });

  it('accept only canonical text', () => {
    expect(isId('00000000000000000000000000')).toBe(true);
    expect(isId('7ZZZZZZZZZZZZZZZZZZZZZZZZZ')).toBe(true);
    expect(isId('80000000000000000000000000')).toBe(false);
    expect(isId('0000000000000000000000000U')).toBe(false);
    expect(isId('0000000000000000000000000a')).toBe(false);
    expect(isId('000')).toBe(false);
  });

  it('rise strictly from the default clock and randomness', () => {
    const g = new IdGenerator();
    const ids = Array.from({ length: 1000 }, () => g.next());
    expect([...ids].sort()).toEqual(ids);
    expect(new Set(ids).size).toBe(ids.length);
  });
});

function record(r: (typeof vectors.ink_batch.records)[number]): InkRecord {
  const rec: InkRecord = { id: r.id, stroke: unhex(r.stroke_hex) };
  if ('xf' in r && r.xf) rec.xf = r.xf as Matrix;
  if ('style' in r && r.style) {
    const s = r.style as { colour_code?: number; custom_rgbt?: number[]; width?: number };
    rec.style = {};
    if (s.colour_code !== undefined) {
      const [cr = 0, cg = 0, cb = 0, tone = 0] = s.custom_rgbt ?? [];
      const colour: ColourCode = s.custom_rgbt
        ? { code: 255, r: cr, g: cg, b: cb, tone: tone as 0 | 1 }
        : { code: s.colour_code };
      rec.style.colour = colour;
    }
    if (s.width !== undefined) rec.style.width = s.width;
  }
  if ('author' in r && r.author) rec.author = r.author;
  return rec;
}

describe('ink batch v1', () => {
  it('encodes and decodes the shared vector byte for byte', () => {
    const v = vectors.ink_batch;
    const batch = { page: v.page, rev: v.rev, records: v.records.map(record) };
    expect(hex(encodeInkBatch(batch))).toBe(v.hex);
    expect(decodeInkBatch(unhex(v.hex))).toEqual(batch);
    const e = vectors.empty_batch;
    expect(hex(encodeInkBatch({ page: e.page, rev: 0, records: [] }))).toBe(e.hex);
  });
});

describe('call frame', () => {
  it('encodes and decodes the shared vector byte for byte', () => {
    const f = vectors.call_frame;
    const frame = { name: f.name, args: f.args, payload: unhex(f.payload_hex) };
    expect(hex(encodeCallFrame(frame))).toBe(f.hex);
    expect(decodeCallFrame(unhex(f.hex))).toEqual(frame);
  });
});

describe('synthetic strokes', () => {
  it('match the vector that paigares-ink decodes', () => {
    const v = vectors.synthetic_stroke;
    const bytes = encodeSyntheticStroke({
      tool: 'fountain',
      colour: v.colour,
      width: v.width,
      t0: v.t0,
      dur: v.dur,
      points: v.points as [number, number][],
    });
    expect(hex(bytes)).toBe(v.hex);
    expect(strokeBounds(bytes)).toEqual({ x: 10, y: 20, w: 20.5, h: 60 });
  });
});

describe('request batches the core rejects', () => {
  it('are rejected by the mock with the same keys', async () => {
    const v = vectors.request_rejects;
    const api = new MockBackend();
    const { session } = await api.call('session.open', {});
    // The mock checks the request before it looks for the page.
    for (const c of v.cases) {
      const error = await api
        .call('ink.add', { session, page: v.page, payload: unhex(c.hex) })
        .then(
          () => undefined,
          (e: unknown) => e,
        );
      expect(error).toBeInstanceOf(BackendError);
      const e = error as BackendError;
      expect(e.msgKey).toBe(c.msg_key);
      expect(e.params).toMatchObject({ reason: c.reason, index: c.index });
    }
  });
});
