// A small reader and writer of the stroke format v1 (crates/ink/README.md), for the mock backend
// and its demo data: bounds for `ink_bottom` and undo locations, and synthetic strokes without
// pressure, tilt or times. The real codec is paigares-ink, compiled to WASM for the ink engine.

import type { Matrix, PageRect, Tool } from './model';

/** Quanta per page unit: 1 q = 0.05 units. */
export const QUANTA_PER_UNIT = 20;

const TOOLS: readonly Tool[] = ['fountain', 'ballpoint', 'pencil', 'highlighter'];

/** A synthetic stroke: points in page units, no pressure, tilt or per-point times. */
export interface SyntheticStroke {
  tool: Tool;
  /** Colour byte: ink 0-7, highlighter 16-20. */
  colour: number;
  /** Width in 0.01 page units. */
  width: number;
  /** Pen-down time in ms since the Unix epoch. */
  t0: number;
  /** Duration in ms. */
  dur: number;
  /** Points in page units. */
  points: readonly (readonly [number, number])[];
}

/** Encodes a synthetic stroke in the stroke format v1 (input kind "synthetic"). */
export function encodeSyntheticStroke(s: SyntheticStroke): Uint8Array {
  if (s.points.length < 1 || s.points.length > 65_535) throw new RangeError('1 to 65535 points');
  const out: number[] = [
    1,
    3 << 5,
    TOOLS.indexOf(s.tool),
    1,
    s.colour,
    s.width & 0xff,
    s.width >> 8,
  ];
  uleb(out, s.t0);
  uleb(out, s.dur);
  uleb(out, s.points.length);
  const q = s.points.map(([x, y]) => [
    Math.round(x * QUANTA_PER_UNIT),
    Math.round(y * QUANTA_PER_UNIT),
  ]);
  const [x0 = 0, y0 = 0] = q[0] ?? [];
  zigzag(out, x0);
  zigzag(out, y0);
  for (let axis = 0; axis < 2; axis++) {
    for (let i = 1; i < q.length; i++) {
      zigzag(out, (q[i]?.[axis] ?? 0) - (q[i - 1]?.[axis] ?? 0));
    }
  }
  return Uint8Array.from(out);
}

/**
 * The bounding box of a stroke's points in page units, after `xf`, or undefined when the bytes
 * are not a stroke v1. The stroke width is not included.
 */
export function strokeBounds(bytes: Uint8Array, xf?: Matrix): PageRect | undefined {
  try {
    const r = { b: bytes, p: 0 };
    if (byte(r) !== 1) return undefined;
    const flags = byte(r);
    r.p += 2; // tool, render profile
    if (byte(r) === 255) r.p += 4;
    r.p += 2; // width
    readUleb(r); // t0
    readUleb(r); // dur
    const n = readUleb(r);
    if (n < 1) return undefined;
    let x = readZigzag(r);
    let y = readZigzag(r);
    if (flags & 1) readUleb(r);
    if (flags & 2) {
      readZigzag(r);
      readZigzag(r);
    }
    const xs = [x];
    for (let i = 1; i < n; i++) xs.push((x += readZigzag(r)));
    let minX = Math.min(...xs);
    let maxX = Math.max(...xs);
    let minY = y;
    let maxY = y;
    for (let i = 1; i < n; i++) {
      y += readZigzag(r);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    }
    const k = 1 / QUANTA_PER_UNIT;
    [minX, maxX, minY, maxY] = [minX * k, maxX * k, minY * k, maxY * k];
    if (!xf) return { x: minX, y: minY, w: maxX - minX, h: maxY - minY };
    const [a, b, c, d, e, f] = xf;
    const corners = [
      [minX, minY],
      [maxX, minY],
      [minX, maxY],
      [maxX, maxY],
    ].map(([px = 0, py = 0]) => [a * px + c * py + e, b * px + d * py + f] as const);
    const cx = corners.map((p) => p[0]);
    const cy = corners.map((p) => p[1]);
    const x1 = Math.min(...cx);
    const y1 = Math.min(...cy);
    return { x: x1, y: y1, w: Math.max(...cx) - x1, h: Math.max(...cy) - y1 };
  } catch {
    return undefined;
  }
}

/** The smallest rectangle holding all given ones, or undefined for none. */
export function unionRect(rects: readonly (PageRect | undefined)[]): PageRect | undefined {
  let out: PageRect | undefined;
  for (const r of rects) {
    if (!r) continue;
    if (!out) {
      out = { ...r };
      continue;
    }
    const x = Math.min(out.x, r.x);
    const y = Math.min(out.y, r.y);
    out = {
      x,
      y,
      w: Math.max(out.x + out.w, r.x + r.w) - x,
      h: Math.max(out.y + out.h, r.y + r.h) - y,
    };
  }
  return out;
}

function uleb(out: number[], value: number): void {
  let v = value;
  while (v >= 0x80) {
    out.push((v % 0x80) | 0x80);
    v = Math.floor(v / 0x80);
  }
  out.push(v);
}

function zigzag(out: number[], v: number): void {
  uleb(out, v >= 0 ? v * 2 : -v * 2 - 1);
}

interface Cursor {
  b: Uint8Array;
  p: number;
}

function byte(r: Cursor): number {
  const v = r.b[r.p++];
  if (v === undefined) throw new RangeError('truncated');
  return v;
}

function readUleb(r: Cursor): number {
  let v = 0;
  let scale = 1;
  for (let i = 0; i < 8; i++) {
    const b = byte(r);
    v += (b & 0x7f) * scale;
    if (!(b & 0x80)) return v;
    scale *= 0x80;
  }
  throw new RangeError('over-long LEB128');
}

function readZigzag(r: Cursor): number {
  const u = readUleb(r);
  return u % 2 === 0 ? u / 2 : -(u + 1) / 2;
}
