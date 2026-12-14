import { decodeInkBatch, encodeInkBatch } from '@paigares/api';
import { encodeSyntheticStroke } from '@paigares/api/mock';
import { describe, expect, it } from 'vitest';
import { PENCIL_OPACITY } from '../engine';
import { wasmBytes } from './bytes';
import {
  CORE_SAMPLE_STRIDE,
  InkCore,
  InkCoreError,
  boxEmpty,
  boxUnion,
  boxesMeet,
  replayPath,
  type PathSink,
} from './core';

/** A horizontal stroke of width 2 from (x, y), 50 units long, as the mock backend encodes it. */
function line(x: number, y: number, tool: 'fountain' | 'pencil' = 'fountain'): Uint8Array {
  return encodeSyntheticStroke({
    tool,
    colour: 1,
    width: 200,
    t0: 1_765_000_000_000,
    dur: 100,
    points: Array.from({ length: 11 }, (_, i) => [x + i * 5, y] as const),
  });
}

/** Counts what a path draws. */
function tally(cmds: Float32Array) {
  const seen = { move: 0, line: 0, quad: 0, close: 0 };
  const sink: PathSink = {
    moveTo: () => void seen.move++,
    lineTo: () => void seen.line++,
    quadraticCurveTo: () => void seen.quad++,
    closePath: () => void seen.close++,
  };
  replayPath(sink, cmds);
  return seen;
}

/** Feeds samples (x, y in units, t in ms) to the live stroke, `per` at a time. */
function write(core: InkCore, points: [number, number, number][], per: number, predict = 0) {
  const curves: number[] = [];
  for (let at = 0; at < points.length; at += per) {
    const chunk = points.slice(at, at + per);
    const buf = core.sampleBuffer(chunk.length + predict);
    const put = (i: number, [x, y, t]: [number, number, number]) => {
      buf.set(
        [Math.round(x * 20), Math.round(y * 20), 500, 0, 0, Math.round(t * 2)],
        i * CORE_SAMPLE_STRIDE,
      );
    };
    chunk.forEach((p, i) => put(i, p));
    const last = chunk[chunk.length - 1] as [number, number, number];
    for (let i = 0; i < predict; i++) put(chunk.length + i, [last[0] + 2, last[1], last[2] + 8]);
    const delta = core.livePush(chunk.length, predict);
    expect(delta.taken).toBe(chunk.length);
    curves.push(tally(delta.commit).quad);
    expect(tally(delta.tip).close).toBe(1);
  }
  return curves;
}

describe('InkCore', () => {
  it('loads the build of this package and outlines a stroke of the mock backend', async () => {
    const core = await InkCore.load(await wasmBytes());
    const o = core.outline(line(100, 100));
    expect(o.tool).toBe(0);
    expect(o.colour).toBe(1);
    expect(o.points).toBe(11);
    expect(o.opacity).toBe(1);
    expect(o.bounds.x0).toBeGreaterThan(98.9);
    expect(o.bounds.x0).toBeLessThan(99.1);
    expect(o.bounds.y1 - o.bounds.y0).toBeCloseTo(2, 3);
    const seen = tally(o.path);
    expect(seen).toMatchObject({ move: 1, close: 1 });
    expect(seen.quad).toBeGreaterThan(20);
  });

  it('applies a transform and a width override', async () => {
    const core = await InkCore.load(await wasmBytes());
    const plain = core.outline(line(100, 100));
    const moved = core.outline(line(100, 100), [2, 0, 0, 2, 10, 0], 400);
    expect(moved.bounds.x0).toBeCloseTo(2 * 100 + 10 - 4, 1);
    expect(moved.bounds.y1 - moved.bounds.y0).toBeCloseTo(8, 2);
    expect(moved.path.length).toBe(plain.path.length);
  });

  it('knows the pencil opacity the live layer uses', async () => {
    const core = await InkCore.load(await wasmBytes());
    expect(core.outline(line(0, 0, 'pencil')).opacity).toBe(PENCIL_OPACITY);
  });

  it('refuses bytes that are no stroke, and a flat transform', async () => {
    const core = await InkCore.load(await wasmBytes());
    expect(() => core.outline(new Uint8Array([1, 2, 3]))).toThrow(InkCoreError);
    expect(() => core.outline(line(0, 0), [0, 0, 0, 0, 0, 0])).toThrow(InkCoreError);
    expect(() => core.livePush(0, 0)).toThrow(InkCoreError);
    // The core still works afterwards.
    expect(core.outline(line(0, 0)).points).toBe(11);
  });

  it('draws a live stroke whose stored form has the same outline, whatever the batches', async () => {
    const core = await InkCore.load(await wasmBytes());
    const points = Array.from(
      { length: 120 },
      (_, i) => [100 + i * 1.5, 200 + 20 * Math.sin(i / 6), i * 4] as [number, number, number],
    );
    const begin = () =>
      core.liveBegin({
        tool: 0,
        colour: 0,
        width: 230,
        input: 0,
        pressure: true,
        tilt: false,
        t0: 1_765_000_000_000,
      });

    begin();
    const oneByOne = write(core, points, 1).reduce((a, b) => a + b, 0);
    const first = core.liveEnd();
    begin();
    const batched = write(core, points, 7, 2).reduce((a, b) => a + b, 0);
    const second = core.liveEnd();

    expect(second).toEqual(first);
    const stored = core.outline(first);
    expect(stored.points).toBe(120);
    // Every curve of the outline is committed once, except those of the last tip.
    const total = tally(stored.path).quad;
    expect(oneByOne).toBeGreaterThan(total * 0.8);
    expect(oneByOne).toBeLessThanOrEqual(total);
    expect(batched).toBeLessThanOrEqual(oneByOne);

    // The stroke travels through the ink batch format unchanged.
    const page = '01KC8X1X1X1X1X1X1X1X1X1X1X';
    const batch = encodeInkBatch({ page, rev: 0, records: [{ id: page, stroke: first }] });
    expect(decodeInkBatch(batch).records[0]?.stroke).toEqual(first);
  });

  it('shows the first point at once', async () => {
    const core = await InkCore.load(await wasmBytes());
    core.liveBegin({
      tool: 1,
      colour: 0,
      width: 200,
      input: 0,
      pressure: false,
      tilt: false,
      t0: 0,
    });
    core.sampleBuffer(1).set([2000, 2000, 0, 0, 0, 0]);
    const delta = core.livePush(1, 0);
    expect(delta.commit.length).toBe(0);
    expect(boxEmpty(delta.commitBounds)).toBe(true);
    expect(delta.tipBounds.x1 - delta.tipBounds.x0).toBeCloseTo(2, 2);
    core.liveCancel();
    expect(() => core.liveEnd()).toThrow(InkCoreError);
  });

  it('keeps a page index: hit, cut, lasso, pick, bounds', async () => {
    const core = await InkCore.load(await wasmBytes());
    const a = core.scenePut(1, 10, line(100, 100));
    core.scenePut(1, 11, line(100, 120));
    core.scenePut(2, 12, line(100, 100));
    expect(a.y0).toBeLessThan(99.1);

    expect([...core.sceneHit(1, 125, 90, 125, 130, 1)]).toEqual([10, 11]);
    expect([...core.sceneHit(2, 125, 90, 125, 95, 1)]).toEqual([]);
    expect(core.scenePick(1, 120, 101, 3)).toBe(10);
    expect(core.scenePick(1, 120, 300, 3)).toBeUndefined();

    const polygon = new Float32Array([90, 90, 160, 90, 160, 110, 90, 110]);
    expect([...core.sceneLasso(1, polygon)]).toEqual([10]);

    const both = core.sceneBounds(1);
    expect(both.y1).toBeGreaterThan(120.9);
    expect(core.sceneBounds(1, new Uint32Array([11])).y0).toBeGreaterThan(118);
    expect(boxEmpty(core.sceneBounds(9))).toBe(true);
    expect(boxEmpty(core.sceneBounds(1, new Uint32Array([99])))).toBe(true);

    // The precise eraser: radius 3 plus half the width leaves a gap from 121 to 129.
    const cuts = core.sceneErase(1, 125, 100, 125, 100, 3, 50);
    expect(cuts).toHaveLength(1);
    expect(cuts[0]?.parent).toBe(10);
    expect(cuts[0]?.pieces.map((p) => p.handle)).toEqual([50, 51]);
    const [left, right] = cuts[0]?.pieces ?? [];
    expect(core.outline(left?.bytes ?? new Uint8Array()).points).toBe(6);
    expect(left?.bounds.x1).toBeCloseTo(121 + 1.6, 1);
    expect(right?.bounds.x0).toBeCloseTo(129 - 1.6, 1);
    expect(core.sceneErase(1, 125, 100, 125, 100, 3, 60)).toEqual([]);

    const moved = core.sceneTransform(1, 11, [1, 0, 0, 1, 0, 300]);
    expect(moved.y0).toBeGreaterThan(418);
    expect(core.sceneRemove(1, 11)).toBe(true);
    expect(core.sceneRemove(1, 11)).toBe(false);
    core.sceneDrop(1);
    expect(boxEmpty(core.sceneBounds(1))).toBe(true);
  });
});

describe('boxes', () => {
  it('union and overlap treat the empty box as nothing', () => {
    const a = { x0: 0, y0: 0, x1: 2, y1: 2 };
    const b = { x0: 1, y0: 1, x1: 5, y1: 3 };
    const empty = { x0: 0, y0: 0, x1: -1, y1: -1 };
    expect(boxUnion(a, b)).toEqual({ x0: 0, y0: 0, x1: 5, y1: 3 });
    expect(boxUnion(a, empty)).toBe(a);
    expect(boxUnion(empty, b)).toBe(b);
    expect(boxesMeet(a, b)).toBe(true);
    expect(boxesMeet(a, { x0: 3, y0: 0, x1: 4, y1: 1 })).toBe(false);
    expect(boxesMeet(a, empty)).toBe(false);
  });
});
