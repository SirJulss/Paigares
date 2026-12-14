import { describe, expect, it } from 'vitest';
import { HANDLE_PX, Overlay } from './overlay';
import type { InkTheme } from './theme';

interface Call {
  op: string;
  args: unknown[];
  fillStyle: unknown;
  alpha: number;
}

/** A 2d context that records what is drawn; enough for the overlay's calls. */
function recorder() {
  const calls: Call[] = [];
  const ctx: Record<string, unknown> = { fillStyle: '', strokeStyle: '', globalAlpha: 1 };
  for (const op of [
    'setTransform',
    'clearRect',
    'fillRect',
    'strokeRect',
    'drawImage',
    'setLineDash',
    'beginPath',
    'moveTo',
    'lineTo',
    'stroke',
  ]) {
    ctx[op] = (...args: unknown[]) =>
      calls.push({ op, args, fillStyle: ctx.fillStyle, alpha: ctx.globalAlpha as number });
  }
  const canvas = { width: 0, height: 0, getContext: () => ctx } as unknown as HTMLCanvasElement;
  return { canvas, calls };
}

const theme = { lasso: '#2f6f6a', lassoFill: 'rgba(47, 111, 106, 0.08)', paper: '#fffdf8' };

describe('the selection on the overlay', () => {
  it('marks the selected strokes themselves and lays no tint over the box', () => {
    const { canvas, calls } = recorder();
    const overlay = new Overlay(canvas);
    overlay.resize(800, 600, 1);
    const sprite = { width: 200, height: 100 } as unknown as HTMLCanvasElement;
    const halo = { width: 208, height: 108 } as unknown as HTMLCanvasElement;
    overlay.selection(theme as unknown as InkTheme, {
      sprite,
      halo: { image: halo, pad: 4 },
      box: { x: 100, y: 50, w: 200, h: 100 },
      frame: true,
      alpha: 1,
    });

    const images = calls.filter((c) => c.op === 'drawImage');
    // The halo first, around the strokes and under them, then the strokes.
    expect(images.map((c) => c.args[0])).toEqual([halo, sprite]);
    expect(images[0]?.args.slice(1)).toEqual([96, 46, 208, 108]);
    expect(images[0]?.alpha).toBeLessThan(1);
    // Only the corner handles are filled: no tinted rectangle over unselected ink.
    const fills = calls.filter((c) => c.op === 'fillRect');
    for (const f of fills) expect(f.args[2]).toBe(2 * HANDLE_PX);
    expect(fills.every((f) => f.fillStyle !== theme.lassoFill)).toBe(true);
  });

  it('draws no halo while the selection is dragged', () => {
    const { canvas, calls } = recorder();
    const overlay = new Overlay(canvas);
    overlay.resize(800, 600, 1);
    const sprite = { width: 200, height: 100 } as unknown as HTMLCanvasElement;
    const halo = { width: 208, height: 108 } as unknown as HTMLCanvasElement;
    overlay.selection(theme as unknown as InkTheme, {
      sprite,
      halo: { image: halo, pad: 4 },
      box: { x: 120, y: 60, w: 200, h: 100 },
      frame: false,
      alpha: 1,
    });
    expect(calls.filter((c) => c.op === 'drawImage').map((c) => c.args[0])).toEqual([sprite]);
  });
});
