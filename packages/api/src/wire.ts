// Bytes between the UI and the core (docs/api/test1.md, "Binary transport"): the call frame of a
// binary call and the ink batch v1. The TypeScript twin of crates/model/src/wire.rs; both pass
// the vectors in docs/api/test1-vectors.json.

import { idFromBytes, idToBytes } from './id';
import type { DocId, HighlighterId, InkId, Matrix, PenColour, StrokeId, UserId } from './model';

/** Magic of a call frame. */
export const FRAME_MAGIC = 'PGC1';
/** Magic of an ink batch. */
export const BATCH_MAGIC = 'PGIB';
/** Version of the ink batch layout. */
export const BATCH_VERSION = 1;
/** Bytes before the first record of an ink batch. */
export const BATCH_HEADER_LEN = 36;
/** Most records in the batch of a request (`LIMITS.idsMax`); an answer may hold more. */
export const BATCH_RECORDS_MAX = 10_000;
/** Longest operation name in a call frame. */
export const FRAME_NAME_MAX = 64;
/** Most bytes of JSON arguments in a call frame: 1 MiB (`ARGS_MAX` in the core). */
export const FRAME_ARGS_MAX = 1024 * 1024;
/** Most bytes after the arguments: an ink batch stays under 4 MiB (`PAYLOAD_MAX`). */
export const FRAME_PAYLOAD_MAX = 4 * 1024 * 1024;
/** Most bytes of a whole call frame (`FRAME_MAX`); the core refuses a longer one unread. */
export const FRAME_MAX = 4 + 2 + FRAME_NAME_MAX + 4 + FRAME_ARGS_MAX + FRAME_PAYLOAD_MAX;

const REC_XF = 1;
const REC_STYLE = 2;
const REC_AUTHOR = 4;
const STYLE_COLOUR = 1;
const STYLE_WIDTH = 2;
const CUSTOM_CODE = 255;

/** A colour as the stroke format codes it: ink 0-7, highlighter 16-20, or a custom colour. */
export type ColourCode =
  { code: number } | { code: typeof CUSTOM_CODE; r: number; g: number; b: number; tone: 0 | 1 };

/** Colour or width that replace the stroke's own. */
export interface StyleOverride {
  colour?: ColourCode;
  /** Width in 0.01 page units, at least 1. */
  width?: number;
}

/** One stroke with what is stored next to it. */
export interface InkRecord {
  id: StrokeId;
  /** The stroke in the stroke format v1. */
  stroke: Uint8Array;
  /** The transform, absent for identity. */
  xf?: Matrix;
  /** Colour and width overrides. */
  style?: StyleOverride;
  /** Who wrote it; only in answers of the core. */
  author?: UserId;
}

/** The ink of one page, or some of it. */
export interface InkBatch {
  page: DocId;
  /** The page's change counter; 0 in requests. */
  rev: number;
  records: InkRecord[];
}

/** Why the decoder rejected bytes; `kind` matches `WireErrorKind::as_str` in Rust. */
export class WireError extends Error {
  readonly kind: string;
  readonly offset: number;

  constructor(kind: string, offset: number) {
    super(`${kind} at byte ${offset}`);
    this.name = 'WireError';
    this.kind = kind;
    this.offset = offset;
  }
}

const INKS: readonly InkId[] = ['ink', 'blue', 'red', 'green', 'orange', 'violet', 'teal', 'grey'];
const HIGHLIGHTERS: readonly HighlighterId[] = ['yellow', 'green', 'blue', 'pink', 'orange'];

/** The colour byte of a pen colour. */
export function penColourCode(colour: PenColour): number {
  return 'ink' in colour ? INKS.indexOf(colour.ink) : 16 + HIGHLIGHTERS.indexOf(colour.highlighter);
}

/** The pen colour of a colour byte, or undefined for custom and unknown codes. */
export function penColourFromCode(code: number): PenColour | undefined {
  const ink = INKS[code];
  if (ink !== undefined) return { ink };
  const highlighter = code >= 16 ? HIGHLIGHTERS[code - 16] : undefined;
  return highlighter === undefined ? undefined : { highlighter };
}

/** Whether a matrix is finite, within ±1e6 and invertible (the core's rule, in f32). */
export function isValidMatrix(m: Matrix): boolean {
  const f = Math.fround;
  const [a, b, c, d] = m;
  return (
    m.every((v) => Number.isFinite(v) && Math.abs(f(v)) <= 1e6) &&
    Math.abs(f(f(f(a) * f(d)) - f(f(b) * f(c)))) >= 1e-6
  );
}

// -------------------------------------------------------------------------------------------
// Ink batch
// -------------------------------------------------------------------------------------------

/** Encodes an ink batch. */
export function encodeInkBatch(batch: InkBatch): Uint8Array {
  let size = BATCH_HEADER_LEN;
  for (const r of batch.records) {
    size += 24 + r.stroke.length + (r.xf ? 24 : 0) + (r.style ? 8 : 0) + (r.author ? 16 : 0);
  }
  const out = new Uint8Array(size);
  const view = new DataView(out.buffer);
  out.set(ascii(BATCH_MAGIC), 0);
  out[4] = BATCH_VERSION;
  out.set(idToBytes(batch.page), 8);
  view.setBigUint64(24, BigInt(batch.rev), true);
  view.setUint32(32, batch.records.length, true);
  let p = BATCH_HEADER_LEN;
  for (const r of batch.records) {
    out.set(idToBytes(r.id), p);
    out[p + 16] = (r.xf ? REC_XF : 0) | (r.style ? REC_STYLE : 0) | (r.author ? REC_AUTHOR : 0);
    view.setUint32(p + 20, r.stroke.length, true);
    out.set(r.stroke, p + 24);
    p += 24 + r.stroke.length;
    if (r.xf) {
      for (let i = 0; i < 6; i++) view.setFloat32(p + 4 * i, r.xf[i] ?? 0, true);
      p += 24;
    }
    if (r.style) {
      const { colour, width } = r.style;
      if (colour) {
        out[p] = (out[p] ?? 0) | STYLE_COLOUR;
        out[p + 1] = colour.code;
        if ('r' in colour) out.set([colour.r, colour.g, colour.b, colour.tone], p + 2);
      }
      if (width !== undefined) {
        out[p] = (out[p] ?? 0) | STYLE_WIDTH;
        view.setUint16(p + 6, width, true);
      }
      p += 8;
    }
    if (r.author) {
      out.set(idToBytes(r.author), p);
      p += 16;
    }
  }
  return out;
}

/**
 * Decodes and checks an ink batch, with the same rules as the Rust decoder. The record count is
 * open: the answer of `ink.page` holds every stroke of its page, and nothing limits those.
 */
export function decodeInkBatch(bytes: Uint8Array): InkBatch {
  return decodeBatch(bytes, Infinity);
}

/**
 * Decodes and checks the ink batch of a request (`ink.add`, `ink.erase`), as the core does: as
 * {@link decodeInkBatch}, with at most {@link BATCH_RECORDS_MAX} records (`too_many`).
 */
export function decodeInkRequest(bytes: Uint8Array): InkBatch {
  return decodeBatch(bytes, BATCH_RECORDS_MAX);
}

function decodeBatch(bytes: Uint8Array, max: number): InkBatch {
  const r = new Reader(bytes);
  if (r.text(4) !== BATCH_MAGIC) throw r.error('magic', 0);
  if (r.u8() !== BATCH_VERSION) throw r.error('version', 0);
  if (r.u8() | r.u8() | r.u8()) throw r.error('reserved', 0);
  const page = idFromBytes(r.take(16));
  const rev = Number(r.u64());
  const count = r.u32();
  if (count > max) throw r.error('too_many', 0);
  const records: InkRecord[] = [];
  for (let i = 0; i < count; i++) {
    const id = idFromBytes(r.take(16));
    const flags = r.u8();
    if (flags & ~(REC_XF | REC_STYLE | REC_AUTHOR) || r.u8() | r.u8() | r.u8()) {
      throw r.error('reserved', 0);
    }
    const len = r.u32();
    if (len === 0) throw r.error('empty_stroke', 0);
    const rec: InkRecord = { id, stroke: r.take(len).slice() };
    if (flags & REC_XF) {
      const m = [r.f32(), r.f32(), r.f32(), r.f32(), r.f32(), r.f32()] as Matrix;
      if (!isValidMatrix(m)) throw r.error('transform', 0);
      rec.xf = m;
    }
    if (flags & REC_STYLE) {
      const at = r.pos;
      const style = decodeStyle(r.take(8));
      if (!style) throw new WireError('style', at);
      rec.style = style;
    }
    if (flags & REC_AUTHOR) rec.author = idFromBytes(r.take(16));
    records.push(rec);
  }
  if (r.pos !== bytes.length) throw r.error('trailing', 0);
  const seen = new Set<string>();
  for (const rec of records) {
    if (seen.has(rec.id)) throw new WireError('duplicate_id', BATCH_HEADER_LEN);
    seen.add(rec.id);
  }
  return { page, rev, records };
}

function decodeStyle(b: Uint8Array): StyleOverride | undefined {
  const [flags = 0, code = 0, cr = 0, cg = 0, cb = 0, tone = 0, w0 = 0, w1 = 0] = b;
  if (flags & ~(STYLE_COLOUR | STYLE_WIDTH)) return undefined;
  const style: StyleOverride = {};
  if (flags & STYLE_COLOUR) {
    if (code === CUSTOM_CODE) {
      if (tone !== 0 && tone !== 1) return undefined;
      style.colour = { code: CUSTOM_CODE, r: cr, g: cg, b: cb, tone };
    } else {
      if (cr | cg | cb | tone || penColourFromCode(code) === undefined) return undefined;
      style.colour = { code };
    }
  } else if (code | cr | cg | cb | tone) {
    return undefined;
  }
  const width = w0 | (w1 << 8);
  if (flags & STYLE_WIDTH) {
    if (width === 0) return undefined;
    style.width = width;
  } else if (width !== 0) {
    return undefined;
  }
  return style;
}

// -------------------------------------------------------------------------------------------
// Call frame
// -------------------------------------------------------------------------------------------

/** A binary call: operation name, JSON arguments, and the ink batch of a `command_bin`. */
export interface CallFrame {
  name: string;
  /** JSON text of the arguments without `payload`. */
  args: string;
  payload: Uint8Array;
}

/** Encodes a call frame: magic, u16 name length, name, u32 args length, args, payload. */
export function encodeCallFrame(frame: CallFrame): Uint8Array {
  const name = ascii(frame.name);
  const args = new TextEncoder().encode(frame.args);
  const out = new Uint8Array(10 + name.length + args.length + frame.payload.length);
  const view = new DataView(out.buffer);
  out.set(ascii(FRAME_MAGIC), 0);
  view.setUint16(4, name.length, true);
  out.set(name, 6);
  view.setUint32(6 + name.length, args.length, true);
  out.set(args, 10 + name.length);
  out.set(frame.payload, 10 + name.length + args.length);
  return out;
}

/** Decodes a call frame (the mock and the tests use it; the core has its own). */
export function decodeCallFrame(bytes: Uint8Array): CallFrame {
  const r = new Reader(bytes);
  if (bytes.length > FRAME_MAX) throw r.error('too_large', 0);
  if (r.text(4) !== FRAME_MAGIC) throw r.error('magic', 0);
  const nameLen = r.u16();
  if (nameLen === 0 || nameLen > FRAME_NAME_MAX) throw r.error('name', 0);
  const name = r.text(nameLen);
  if (!/^[a-z._]+$/.test(name)) throw r.error('name', 0);
  const argsLen = r.u32();
  if (argsLen > FRAME_ARGS_MAX) throw r.error('too_large', 0);
  const args = new TextDecoder('utf-8', { fatal: true }).decode(r.take(argsLen));
  return { name, args, payload: bytes.slice(r.pos) };
}

// -------------------------------------------------------------------------------------------

function ascii(text: string): Uint8Array {
  const out = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) out[i] = text.charCodeAt(i) & 0x7f;
  return out;
}

class Reader {
  pos = 0;
  readonly #bytes: Uint8Array;
  readonly #view: DataView;

  constructor(bytes: Uint8Array) {
    this.#bytes = bytes;
    this.#view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  error(kind: string, delta: number): WireError {
    return new WireError(kind, this.pos + delta);
  }

  take(n: number): Uint8Array {
    if (this.pos + n > this.#bytes.length) throw new WireError('truncated', this.pos);
    const s = this.#bytes.subarray(this.pos, this.pos + n);
    this.pos += n;
    return s;
  }

  text(n: number): string {
    return String.fromCharCode(...this.take(n));
  }

  u8(): number {
    return this.take(1)[0] ?? 0;
  }

  u16(): number {
    const at = this.pos;
    this.take(2);
    return this.#view.getUint16(at, true);
  }

  u32(): number {
    const at = this.pos;
    this.take(4);
    return this.#view.getUint32(at, true);
  }

  u64(): bigint {
    const at = this.pos;
    this.take(8);
    return this.#view.getBigUint64(at, true);
  }

  f32(): number {
    const at = this.pos;
    this.take(4);
    return this.#view.getFloat32(at, true);
  }
}
