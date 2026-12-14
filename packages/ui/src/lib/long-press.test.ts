// Fresh beauty round of 13 December 2026, loop 1 of the editor: on touch an icon control had no
// way to say its name (no hover), so Lasso and Auf Seite verschieben… stayed unexplained. A long
// press now shows the name and the lift does not run the action; a tap stays a tap, and the pen
// never shows a name.

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { LONG_PRESS_MS, longPress } from './long-press';

describe('longPress', () => {
  let shown: boolean;
  let penDown: boolean;
  const make = () =>
    longPress({
      penDown: () => penDown,
      show: () => (shown = true),
      hide: () => (shown = false),
    });

  beforeEach(() => {
    vi.useFakeTimers();
    shown = false;
    penDown = false;
  });
  afterEach(() => vi.useRealTimers());

  it('shows the name after a long touch and swallows the click of that press', () => {
    const press = make();
    press.down('touch');
    vi.advanceTimersByTime(LONG_PRESS_MS);
    expect(shown).toBe(true);
    press.up();
    expect(shown).toBe(false);
    expect(press.swallowClick()).toBe(true);
  });

  it('leaves a tap alone: no name, the click runs', () => {
    const press = make();
    press.down('touch');
    vi.advanceTimersByTime(LONG_PRESS_MS - 100);
    press.up();
    vi.advanceTimersByTime(1000);
    expect(shown).toBe(false);
    expect(press.swallowClick()).toBe(false);
  });

  it('ignores the pen and the mouse (they hover)', () => {
    const press = make();
    for (const type of ['pen', 'mouse']) {
      press.down(type);
      vi.advanceTimersByTime(LONG_PRESS_MS * 2);
      expect(shown).toBe(false);
      press.up();
      expect(press.swallowClick()).toBe(false);
    }
  });

  it('shows nothing while the pen is down on the page (a resting palm)', () => {
    const press = make();
    penDown = true;
    press.down('touch');
    vi.advanceTimersByTime(LONG_PRESS_MS);
    expect(shown).toBe(false);
    penDown = false;
    press.down('touch');
    penDown = true;
    vi.advanceTimersByTime(LONG_PRESS_MS);
    expect(shown).toBe(false);
  });

  it('runs no timer once the finger is gone (budget row 12)', () => {
    const press = make();
    press.down('touch');
    press.cancel();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('does not eat the next tap when the long press ended without a click', () => {
    const press = make();
    press.down('touch');
    vi.advanceTimersByTime(LONG_PRESS_MS);
    press.up();
    press.down('touch');
    press.up();
    expect(press.swallowClick()).toBe(false);
  });
});
