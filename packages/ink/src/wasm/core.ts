// The Rust ink core (crates/ink through crates/ink/wasm) as a class. One instance per thread:
// the main thread uses it for the live stroke and the page index, each tile renderer for
// outlines. The interface is a handful of plain exports over two byte buffers; the layouts are
// documented in crates/ink/wasm/src/lib.rs.

import type { Matrix } from '@paigares/api';

/** The interface version this loader speaks (`ABI` in crates/ink/wasm). */
export const ABI = 1;

/** Values per sample in {@link InkCore.livePush}: x, y, pressure, tiltX, tiltY, t. */
export const CORE_SAMPLE_STRIDE = 6;

/** `handles` of {@link InkCore.sceneBounds} for the whole page. */
const ALL = 0xffff_ffff;

/** A rectangle in page units by its corners; empty when `x1 < x0`. */
export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/** Whether a box holds nothing. */
export function boxEmpty(b: Box): boolean {
  return b.x1 < b.x0 || b.y1 < b.y0;
}

/** The smallest box holding both. */
export function boxUnion(a: Box, b: Box): Box {
  if (boxEmpty(a)) return b;
  if (boxEmpty(b)) return a;
  return {
    x0: Math.min(a.x0, b.x0),
    y0: Math.min(a.y0, b.y0),
    x1: Math.max(a.x1, b.x1),
    y1: Math.max(a.y1, b.y1),
  };
}

/** Whether two boxes share a point. */
export function boxesMeet(a: Box, b: Box): boolean {
  return (
    !boxEmpty(a) && !boxEmpty(b) && a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1
  );
}

/** The empty box. */
export const EMPTY_BOX: Box = { x0: 0, y0: 0, x1: -1, y1: -1 };

/** The outline of a stored stroke with what a painter needs to fill it. */
export interface Outline {
  /** The box around the shape in page units. */
  bounds: Box;
  /** Tool code: 0 fountain pen, 1 ballpoint, 2 pencil, 3 highlighter. */
  tool: number;
  /** Colour byte of the stroke: ink 0 to 7, highlighter 16 to 20, 255 custom. */
  colour: number;
  /** r, g, b and tone (0 picked on light paper, 1 on dark) of a custom colour. */
  custom: [number, number, number, number];
  points: number;
  /** Opacity of the fill under the stroke's render profile. */
  opacity: number;
  /** Path commands, see {@link replayPath}. */
  path: Float32Array;
}

/** What one {@link InkCore.livePush} returns. */
export interface LiveDelta {
  /**
   * The part of the shape that became final, to draw once; with its box. The arrays of a delta
   * are valid until the next call into the core.
   */
  commit: Float32Array;
  commitBounds: Box;
  /** The rest up to the pen and through the predicted samples, to redraw every time. */
  tip: Float32Array;
  tipBounds: Box;
  /** Samples taken; fewer than given when the stroke is full (65,535 points). */
  taken: number;
  /** Samples in the stroke so far. */
  points: number;
}

/** A piece the precise eraser left over. */
export interface CutPiece {
  handle: number;
  bytes: Uint8Array;
  bounds: Box;
}

/** What the precise eraser did to one stroke. */
export interface Cut {
  parent: number;
  pieces: CutPiece[];
}

/** A failed call into the core; `status` is a `Status` of crates/ink/wasm. */
export class InkCoreError extends Error {
  readonly status: number;

  constructor(call: string, status: number) {
    super(`${call} failed with status ${status}`);
    this.name = 'InkCoreError';
    this.status = status;
  }
}

/** A canvas context or `Path2D`: anything that takes path commands. */
export interface PathSink {
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  quadraticCurveTo(cx: number, cy: number, x: number, y: number): void;
  closePath(): void;
}

/**
 * Replays path commands from the core into a context or a `Path2D`. Fill the result with the
 * nonzero rule (the default): an outline may cross itself.
 */
export function replayPath(sink: PathSink, cmds: Float32Array): void {
  const n = cmds.length;
  let i = 0;
  while (i < n) {
    switch (cmds[i]) {
      case 0:
        sink.moveTo(cmds[i + 1] as number, cmds[i + 2] as number);
        i += 3;
        break;
      case 1:
        sink.lineTo(cmds[i + 1] as number, cmds[i + 2] as number);
        i += 3;
        break;
      case 2:
        sink.quadraticCurveTo(
          cmds[i + 1] as number,
          cmds[i + 2] as number,
          cmds[i + 3] as number,
          cmds[i + 4] as number,
        );
        i += 5;
        break;
      default:
        sink.closePath();
        i += 1;
    }
  }
}

interface Exports {
  memory: WebAssembly.Memory;
  pg_abi(): number;
  pg_in(len: number): number;
  pg_out(): number;
  pg_out_len(): number;
  pg_outline(len: number, hasXf: number, width: number): number;
  pg_live_begin(
    tool: number,
    colour: number,
    width: number,
    input: number,
    channels: number,
    t0: number,
  ): number;
  pg_live_push(n: number, predicted: number): number;
  pg_live_end(): number;
  pg_live_cancel(): void;
  pg_scene_put(page: number, handle: number, len: number, hasXf: number, width: number): number;
  pg_scene_remove(page: number, handle: number): number;
  pg_scene_drop(page: number): number;
  pg_scene_transform(page: number, handle: number, hasXf: number): number;
  pg_scene_hit(page: number, ax: number, ay: number, bx: number, by: number, r: number): number;
  pg_scene_erase(
    page: number,
    ax: number,
    ay: number,
    bx: number,
    by: number,
    r: number,
    next: number,
  ): number;
  pg_scene_lasso(page: number, points: number): number;
  pg_scene_pick(page: number, x: number, y: number, slack: number): number;
  pg_scene_bounds(page: number, handles: number): number;
  pg_selftest(seed: number, rounds: number): number;
}

/** The bytes of the module: decoded from the generated wasm/paigares_ink.wasm.js. */
export async function wasmBytes(): Promise<Uint8Array<ArrayBuffer>> {
  const { default: base64 } = await import('../../wasm/paigares_ink.wasm.js');
  const text = atob(base64);
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
  return bytes;
}

function boxAt(f: Float32Array, at: number): Box {
  return {
    x0: f[at] as number,
    y0: f[at + 1] as number,
    x1: f[at + 2] as number,
    y1: f[at + 3] as number,
  };
}

/** One instance of the ink core. */
export class InkCore {
  readonly #x: Exports;
  /** Scratch for {@link livePush}: grows, never shrinks, so the pen path does not allocate. */
  #samples = new Int32Array(64 * CORE_SAMPLE_STRIDE);

  private constructor(exports: Exports) {
    this.#x = exports;
  }

  /**
   * Instantiates the module. Without `bytes` it loads the build of this package
   * ({@link wasmBytes}); pass the same bytes to a worker so it does not decode them again.
   */
  static async load(bytes?: BufferSource): Promise<InkCore> {
    const source = bytes ?? (await wasmBytes());
    const { instance } = await WebAssembly.instantiate(source, {});
    const exports = instance.exports as unknown as Exports;
    const abi = exports.pg_abi();
    if (abi !== ABI) {
      throw new Error(`paigares_ink.wasm speaks interface ${abi}, this build needs ${ABI}`);
    }
    return new InkCore(exports);
  }

  #write(bytes: Uint8Array, extra = 0): Uint8Array {
    const ptr = this.#x.pg_in(bytes.length + extra);
    const view = new Uint8Array(this.#x.memory.buffer, ptr, bytes.length + extra);
    view.set(bytes);
    return view;
  }

  #writeStroke(stroke: Uint8Array, xf: Matrix | undefined): void {
    const view = this.#write(stroke, xf ? 24 : 0);
    if (xf) {
      const data = new DataView(view.buffer, view.byteOffset + stroke.length, 24);
      for (let i = 0; i < 6; i++) data.setFloat32(i * 4, xf[i] as number, true);
    }
  }

  /** A copy of the output buffer; copying makes it aligned and safe from the next call. */
  #out(): ArrayBuffer {
    const ptr = this.#x.pg_out();
    const len = this.#x.pg_out_len();
    return this.#x.memory.buffer.slice(ptr, ptr + len) as ArrayBuffer;
  }

  #check(call: string, status: number): number {
    if (status < 0) throw new InkCoreError(call, status);
    return status;
  }

  /** The outline of a stroke in page units, after `xf`, with `width` (0.01 units) overriding. */
  outline(stroke: Uint8Array, xf?: Matrix, width?: number): Outline {
    this.#writeStroke(stroke, xf);
    this.#check('outline', this.#x.pg_outline(stroke.length, xf ? 1 : 0, width ?? 0));
    const f = new Float32Array(this.#out());
    return {
      bounds: boxAt(f, 0),
      tool: f[4] as number,
      colour: f[5] as number,
      custom: [f[6] as number, f[7] as number, f[8] as number, f[9] as number],
      points: f[10] as number,
      opacity: f[11] as number,
      path: f.subarray(12),
    };
  }

  /**
   * Starts the live stroke. `tool` and `colour` are the stroke format's codes, `width` is in
   * 0.01 units, `input` 0 pen, 1 touch, 2 mouse, `t0` the wall clock in ms.
   */
  liveBegin(o: {
    tool: number;
    colour: number;
    width: number;
    input: number;
    pressure: boolean;
    tilt: boolean;
    t0: number;
  }): void {
    const channels = (o.pressure ? 1 : 0) | (o.tilt ? 2 : 0);
    this.#check(
      'liveBegin',
      this.#x.pg_live_begin(o.tool, o.colour, o.width, o.input, channels, o.t0),
    );
  }

  /**
   * The scratch array for the next {@link livePush}, with room for `samples` samples of
   * {@link CORE_SAMPLE_STRIDE} values: x and y in quanta, pressure 0 to 1023, tilt in degrees,
   * time in 0.5 ms since pen-down.
   */
  sampleBuffer(samples: number): Int32Array {
    const need = samples * CORE_SAMPLE_STRIDE;
    if (this.#samples.length < need) this.#samples = new Int32Array(need * 2);
    return this.#samples;
  }

  /**
   * Feeds the first `n` samples of {@link sampleBuffer} and draws `predicted` more without
   * keeping them. Returns what to draw.
   */
  livePush(n: number, predicted: number): LiveDelta {
    const count = (n + predicted) * CORE_SAMPLE_STRIDE;
    const src = new Uint8Array(this.#samples.buffer, 0, count * 4);
    this.#write(src);
    this.#check('livePush', this.#x.pg_live_push(n, predicted));
    // On the pen path the result is read in place when it is aligned (it always is with Rust's
    // allocator); the caller draws it before the next call into the core.
    const ptr = this.#x.pg_out();
    const f =
      ptr % 4 === 0
        ? new Float32Array(this.#x.memory.buffer, ptr, this.#x.pg_out_len() >> 2)
        : new Float32Array(this.#out());
    const commitLen = f[8] as number;
    const tipLen = f[9] as number;
    return {
      commitBounds: boxAt(f, 0),
      tipBounds: boxAt(f, 4),
      taken: f[10] as number,
      points: f[11] as number,
      commit: f.subarray(12, 12 + commitLen),
      tip: f.subarray(12 + commitLen, 12 + commitLen + tipLen),
    };
  }

  /** Ends the live stroke and returns it in the stroke format v1. */
  liveEnd(): Uint8Array {
    this.#check('liveEnd', this.#x.pg_live_end());
    return new Uint8Array(this.#out());
  }

  /** Drops the live stroke. */
  liveCancel(): void {
    this.#x.pg_live_cancel();
  }

  /** Adds or replaces a stroke of a page's index and returns the box around its ink. */
  scenePut(page: number, handle: number, stroke: Uint8Array, xf?: Matrix, width?: number): Box {
    this.#writeStroke(stroke, xf);
    this.#check(
      'scenePut',
      this.#x.pg_scene_put(page, handle, stroke.length, xf ? 1 : 0, width ?? 0),
    );
    return boxAt(new Float32Array(this.#out()), 0);
  }

  sceneRemove(page: number, handle: number): boolean {
    return this.#x.pg_scene_remove(page, handle) === 1;
  }

  sceneDrop(page: number): void {
    this.#x.pg_scene_drop(page);
  }

  /** Sets a stroke's transform and returns the new box around its ink. */
  sceneTransform(page: number, handle: number, xf: Matrix | undefined): Box {
    const ptr = this.#x.pg_in(xf ? 24 : 0);
    if (xf) {
      const data = new DataView(this.#x.memory.buffer, ptr, 24);
      for (let i = 0; i < 6; i++) data.setFloat32(i * 4, xf[i] as number, true);
    }
    this.#check('sceneTransform', this.#x.pg_scene_transform(page, handle, xf ? 1 : 0));
    return boxAt(new Float32Array(this.#out()), 0);
  }

  /** The strokes whose ink an eraser of radius `r` touches on its way from a to b. */
  sceneHit(page: number, ax: number, ay: number, bx: number, by: number, r: number): Uint32Array {
    this.#check('sceneHit', this.#x.pg_scene_hit(page, ax, ay, bx, by, r));
    return new Uint32Array(this.#out());
  }

  /**
   * Cuts every stroke the eraser touches. The pieces join the index with the handles `next`,
   * `next + 1`, … in the order returned.
   */
  sceneErase(
    page: number,
    ax: number,
    ay: number,
    bx: number,
    by: number,
    r: number,
    next: number,
  ): Cut[] {
    const count = this.#check(
      'sceneErase',
      this.#x.pg_scene_erase(page, ax, ay, bx, by, r, next),
    );
    if (count === 0) return [];
    const out = this.#out();
    const data = new DataView(out);
    const cuts: Cut[] = [];
    let at = 0;
    for (let c = 0; c < count; c++) {
      const parent = data.getUint32(at, true);
      const n = data.getUint32(at + 4, true);
      at += 8;
      const pieces: CutPiece[] = [];
      for (let p = 0; p < n; p++) {
        const handle = data.getUint32(at, true);
        const len = data.getUint32(at + 4, true);
        const bounds = boxAt(new Float32Array(out, at + 8, 4), 0);
        at += 24;
        pieces.push({ handle, bounds, bytes: new Uint8Array(out, at, len) });
        at += (len + 3) & ~3;
      }
      cuts.push({ parent, pieces });
    }
    return cuts;
  }

  /** The strokes a lasso selects; `polygon` holds x, y pairs in page units. */
  sceneLasso(page: number, polygon: Float32Array): Uint32Array {
    this.#write(new Uint8Array(polygon.buffer, polygon.byteOffset, polygon.byteLength));
    this.#check('sceneLasso', this.#x.pg_scene_lasso(page, polygon.length >> 1));
    return new Uint32Array(this.#out());
  }

  /** The stroke a tap at (x, y) selects, within `slack` units of its ink. */
  scenePick(page: number, x: number, y: number, slack: number): number | undefined {
    const found = this.#check('scenePick', this.#x.pg_scene_pick(page, x, y, slack));
    return found === 1 ? new Uint32Array(this.#out())[0] : undefined;
  }

  /** The box around the ink of the given strokes, or of the whole page without `handles`. */
  sceneBounds(page: number, handles?: Uint32Array): Box {
    if (handles) {
      this.#write(new Uint8Array(handles.buffer, handles.byteOffset, handles.byteLength));
    }
    const found = this.#check(
      'sceneBounds',
      this.#x.pg_scene_bounds(page, handles ? handles.length : ALL),
    );
    return found === 1 ? boxAt(new Float32Array(this.#out()), 0) : EMPTY_BOX;
  }

  /** The digest of the core's self test; equal on every platform (crates/ink/tests/golden). */
  selftest(seed: number, rounds: number): bigint {
    this.#check('selftest', this.#x.pg_selftest(seed, rounds));
    return new DataView(this.#out()).getBigUint64(0, true);
  }
}
