import { IdGenerator, type InkRecord } from '@paigares/api';
import { encodeSyntheticStroke } from '@paigares/api/mock';
import { describe, expect, it, vi } from 'vitest';
import { wasmBytes } from '../wasm/bytes';
import { InkCore } from '../wasm/core';
import { allStrokesOf, strokesOf } from './prepare';

const ids = new IdGenerator();

function line(y: number, width = 200): Uint8Array {
  return encodeSyntheticStroke({
    tool: 'fountain',
    colour: 1,
    width,
    t0: 1_765_000_000_000,
    dur: 100,
    points: Array.from({ length: 11 }, (_, i) => [100 + i * 5, y] as const),
  });
}

function records(n: number): InkRecord[] {
  return Array.from({ length: n }, (_, i) => ({ id: ids.next(), stroke: line(100 + i * 20) }));
}

describe('strokesOf', () => {
  it('gives every record a handle, its bytes and the box of the core’s page index', async () => {
    const core = await InkCore.load(await wasmBytes());
    const list = records(3);
    const put = allStrokesOf(core, list);
    expect(put.map((s) => s.handle)).toEqual([1, 2, 3]);
    expect(put.map((s) => s.bytes)).toEqual(list.map((r) => r.stroke));
    // The same box the engine gets when it indexes the stroke for the editor.
    const box = core.scenePut(900, 1, list[1]?.stroke as Uint8Array);
    core.sceneDrop(900);
    expect(put[1]?.bounds).toEqual(box);
    expect(put[0]?.xf).toBeUndefined();
    expect(put[0]?.colour).toBeUndefined();
    expect(put[0]?.width).toBeUndefined();
  });

  it('applies the transform and the width override to the box and passes the style on', async () => {
    const core = await InkCore.load(await wasmBytes());
    const plain = allStrokesOf(core, [{ id: ids.next(), stroke: line(100) }])[0];
    const [moved, wide, tinted] = allStrokesOf(core, [
      { id: ids.next(), stroke: line(100), xf: [2, 0, 0, 2, 10, 20] },
      { id: ids.next(), stroke: line(100), style: { width: 400 } },
      { id: ids.next(), stroke: line(100), style: { colour: { code: 17 } } },
    ]);
    expect(moved?.xf).toEqual([2, 0, 0, 2, 10, 20]);
    expect(moved?.bounds.x0).toBeGreaterThan(205);
    expect(moved?.bounds.x1).toBeLessThan(315);
    expect(wide?.width).toBe(400);
    const height = (b: { y0: number; y1: number } | undefined) => (b ? b.y1 - b.y0 : 0);
    expect(height(wide?.bounds)).toBeCloseTo(2 * height(plain?.bounds), 3);
    expect(tinted?.colour).toBe(17);
    expect(tinted?.custom).toBeUndefined();
    expect(tinted?.bounds).toEqual(plain?.bounds);
  });

  it('leaves out a stroke the core cannot decode and keeps the order of the rest', async () => {
    const core = await InkCore.load(await wasmBytes());
    const list: InkRecord[] = [
      { id: ids.next(), stroke: line(100) },
      { id: ids.next(), stroke: new Uint8Array([9, 9, 9, 9]) },
      { id: ids.next(), stroke: line(140) },
    ];
    const put = allStrokesOf(core, list);
    expect(put.map((s) => s.handle)).toEqual([1, 3]);
    expect(put.map((s) => s.bytes)).toEqual([list[0]?.stroke, list[2]?.stroke]);
  });

  it('stops between strokes when the slice is over and gives the same list', async () => {
    const core = await InkCore.load(await wasmBytes());
    const list = records(7);
    const whole = allStrokesOf(core, list);
    let calls = 0;
    // The slice is over after every third stroke.
    const steps = strokesOf(core, list, () => ++calls % 3 === 0);
    let yields = 0;
    let sliced;
    for (;;) {
      const step = steps.next();
      if (step.done) {
        sliced = step.value;
        break;
      }
      yields += 1;
    }
    expect(yields).toBe(2);
    expect(sliced).toEqual(whole);
  });

  it('drops its page from the core’s index when it is done and when it is given up', async () => {
    const core = await InkCore.load(await wasmBytes());
    const drop = vi.spyOn(core, 'sceneDrop');
    const put = vi.spyOn(core, 'scenePut');
    allStrokesOf(core, records(2));
    expect(drop).toHaveBeenCalledTimes(1);
    const first = put.mock.calls[0]?.[0];
    expect(drop.mock.calls[0]?.[0]).toBe(first);
    expect(core.sceneBounds(first as number).x1).toBeLessThan(0);

    // A run that is given up half way (the painter was disposed) cleans up too.
    const steps = strokesOf(core, records(4), () => true);
    steps.next();
    const second = put.mock.calls[2]?.[0] as number;
    expect(second).not.toBe(first);
    expect(core.sceneBounds(second).x1).toBeGreaterThan(0);
    steps.return([]);
    expect(drop).toHaveBeenCalledTimes(2);
    expect(core.sceneBounds(second).x1).toBeLessThan(0);
  });
});
